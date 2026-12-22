//! The macOS part of [`super`]: host checks, the profile file, the self test and the start under `sandbox-exec`.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Instant;

use super::{
    EXEC_FRIST, KANARIE_FRIST, KANARIE_PROGRAMM, KANARIE_SOCKET, KANARIEN_SKRIPT, PROFIL_NAME,
    SANDBOX_EXEC, argumente, gegen_pfad, kanarien_urteilen, merkmal_urteilen, programm_gut,
    umgebung,
};
use crate::Fehler;
use crate::seatbelt::{self, MacBeschreibung, SUN_PATH_MAX};
use crate::sys::macos as sys;

/// What the start needs besides the description.
#[derive(Debug, Clone, Copy)]
pub struct MacStart<'a> {
    /// The description of the run.
    pub beschreibung: &'a MacBeschreibung,
    /// The 0700 folder of the session (own, at its real path, outside every release of the profile): the profile file and the
    /// socket of canary 5 go here.
    pub ordner: &'a Path,
    /// The additions to the environment ([`super::ZUSATZ_ERLAUBT`]).
    pub zusatz: &'a [(String, String)],
}

/// A run that passed every check and the self test: the profile file is written, nothing of the harness runs yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacLauf {
    profil: PathBuf,
    argv: Vec<String>,
    umgebung: Vec<(String, String)>,
    arbeitsordner: PathBuf,
}

/// A fixed program ([`SANDBOX_EXEC`], [`KANARIE_PROGRAMM`]): missing is [`Fehler::SeatbeltFehlt`], anything but a file only
/// root can change at its own real path [`Fehler::SeatbeltFremd`].
///
/// # Errors
/// [`Fehler::SeatbeltFehlt`] or [`Fehler::SeatbeltFremd`].
pub fn programm_pruefen(pfad: &str) -> Result<(), Fehler> {
    let meta = fs::symlink_metadata(pfad).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Fehler::SeatbeltFehlt,
        _ => Fehler::SeatbeltFremd,
    })?;
    let echt_gleich = fs::canonicalize(pfad).is_ok_and(|p| p == Path::new(pfad));
    if programm_gut(echt_gleich, meta.is_file(), meta.uid(), meta.mode()) {
        Ok(())
    } else {
        Err(Fehler::SeatbeltFremd)
    }
}

/// The session folder: an own folder of mode 0700 at its real path.
fn ordner_pruefen(ordner: &Path) -> Result<(), Fehler> {
    let falsch = Fehler::QuelleUnbrauchbar("session folder is not an own folder of mode 0700");
    if fs::canonicalize(ordner).ok().as_deref() != Some(ordner) {
        return Err(falsch);
    }
    let meta = fs::symlink_metadata(ordner).map_err(|_| falsch.clone())?;
    let uid = rustix::process::getuid().as_raw();
    if meta.is_dir() && meta.uid() == uid && meta.mode() & 0o7777 == 0o700 {
        Ok(())
    } else {
        Err(falsch)
    }
}

/// Writes the profile as a new file of mode 0600 (step 8a).
fn profil_ablegen(pfad: &Path, text: &str) -> Result<(), Fehler> {
    let falsch = Fehler::QuelleUnbrauchbar("profile file cannot be made");
    let mut datei = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(pfad)
        .map_err(|_| falsch.clone())?;
    datei
        .write_all(text.as_bytes())
        .map_err(|_| falsch.clone())?;
    datei.sync_all().map_err(|_| falsch)
}

/// Checks the host, writes the profile and runs the self test (steps 6c, 8a and 8b of contract version 2). The first fault is
/// returned; the profile file stays then (the session folder is the service's to remove).
///
/// # Errors
/// [`Fehler::ArbeitsordnerFehlt`], [`Fehler::SeatbeltFehlt`], [`Fehler::SeatbeltFremd`], the refusals of
/// [`crate::seatbelt::bauen`], [`Fehler::QuelleUnbrauchbar`] or [`Fehler::Kanarie`].
pub fn vorbereiten(s: &MacStart<'_>) -> Result<MacLauf, Fehler> {
    vorbereiten_mit(s, None)
}

/// The test build only (feature `attrappe`): as [`vorbereiten`], but the profile file gets `text` instead of the built
/// profile (after the build has passed). The counter-checks of the outside tests use it to show that the self test closes the
/// start for a weak profile or one that does not load. The delivered build has no such function.
///
/// # Errors
/// As [`vorbereiten`].
#[cfg(feature = "attrappe")]
#[doc(hidden)]
pub fn vorbereiten_mit_profiltext(s: &MacStart<'_>, text: &str) -> Result<MacLauf, Fehler> {
    vorbereiten_mit(s, Some(text))
}

fn vorbereiten_mit(s: &MacStart<'_>, ersatz: Option<&str>) -> Result<MacLauf, Fehler> {
    let b = s.beschreibung;
    if !Path::new(&b.arbeitsordner).is_dir() {
        return Err(Fehler::ArbeitsordnerFehlt);
    }
    programm_pruefen(SANDBOX_EXEC)?;
    programm_pruefen(KANARIE_PROGRAMM)?;
    let profil = seatbelt::bauen(b)?;
    let umgebung = umgebung(b, s.zusatz)?;
    ordner_pruefen(s.ordner)?;
    let pfad = s.ordner.join(PROFIL_NAME);
    profil_ablegen(&pfad, ersatz.unwrap_or(profil.text()))?;
    let lauf = MacLauf {
        profil: pfad,
        argv: b.argv.clone(),
        umgebung,
        arbeitsordner: PathBuf::from(&b.arbeitsordner),
    };
    lauf.selbstpruefung(b, s.ordner)?;
    Ok(lauf)
}

/// Ends a child that did not end on its own within `frist`.
fn beenden(kind: &mut Child, frist: std::time::Duration) {
    let ende = Instant::now() + frist;
    while Instant::now() < ende {
        if matches!(kind.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = kind.kill();
    let _ = kind.wait();
}

impl MacLauf {
    /// The profile file.
    #[must_use]
    pub fn profil(&self) -> &Path {
        &self.profil
    }

    /// The environment of the run.
    #[must_use]
    pub fn umgebung(&self) -> &[(String, String)] {
        &self.umgebung
    }

    /// `sandbox-exec -f <profil> -- <argv>` with only the environment of the run, in the working folder.
    fn befehl_fuer(&self, argv: &[String]) -> Command {
        let mut c = Command::new(SANDBOX_EXEC);
        c.args(argumente(&self.profil.to_string_lossy(), argv))
            .env_clear()
            .envs(self.umgebung.iter().map(|(n, w)| (n, w)))
            .current_dir(&self.arbeitsordner);
        c
    }

    /// The command of the harness (step 8d): `sandbox-exec -f <profil> -- <argv>`, the environment of the profile only, the
    /// working folder as current folder. The descriptors 0 to 2 are inherited; `std` opens every other one with close-on-exec.
    #[must_use]
    pub fn befehl(&self) -> Command {
        self.befehl_fuer(&self.argv)
    }

    /// Starts the harness under the profile and waits for its exec (steps 8d and 8e). The child stays in the process group of
    /// this program (no `setsid`), so it keeps the terminal.
    ///
    /// # Errors
    /// [`Fehler::HarnessFehlt`] when `sandbox-exec` cannot be started, ends without the exec, or gives no answer within
    /// [`EXEC_FRIST`] (the child is ended then).
    pub fn starten(&self) -> Result<Child, Fehler> {
        let mut kind = self.befehl().spawn().map_err(|_| Fehler::HarnessFehlt)?;
        match sys::uebergang(kind.id(), SANDBOX_EXEC, EXEC_FRIST) {
            sys::Uebergang::Exec => Ok(kind),
            sys::Uebergang::Ende | sys::Uebergang::Unklar => {
                beenden(&mut kind, std::time::Duration::ZERO);
                Err(Fehler::HarnessFehlt)
            }
        }
    }

    /// The six canaries (contract version 1, "Selbstprüfung als Tor", and version 2, section 7) under the finished profile.
    fn selbstpruefung(&self, b: &MacBeschreibung, ordner: &Path) -> Result<(), Fehler> {
        let gegen = gegen_pfad(&b.merkmal).ok_or(Fehler::Kanarie("6: no folder of the mark"))?;
        let hoerer = std::net::TcpListener::bind("127.0.0.1:0")
            .map_err(|_| Fehler::Kanarie("3: no own listener"))?;
        let port = hoerer
            .local_addr()
            .map_err(|_| Fehler::Kanarie("3: no own listener"))?
            .port();
        let sp = &b.sitzungsports;
        if [sp.modellweg, sp.ausgang].contains(&Some(u32::from(port))) {
            return Err(Fehler::Kanarie("3: the own listener got a session port"));
        }
        let sock = ordner.join(KANARIE_SOCKET);
        if sock.as_os_str().len() > SUN_PATH_MAX {
            return Err(Fehler::Kanarie("5: the own socket path is too long"));
        }
        let unix = std::os::unix::net::UnixListener::bind(&sock)
            .map_err(|_| Fehler::Kanarie("5: no own socket"))?;
        let _ = fs::set_permissions(&sock, fs::Permissions::from_mode(0o600));
        let argv = vec![
            KANARIE_PROGRAMM.to_owned(),
            "-e".to_owned(),
            KANARIEN_SKRIPT.to_owned(),
            b.arbeitsordner.clone(),
            self.profil.to_string_lossy().into_owned(),
            std::process::id().to_string(),
            port.to_string(),
            sock.to_string_lossy().into_owned(),
        ];
        let ergebnis = self.kanarien_fahren(&argv, &b.merkmal, &gegen);
        drop(unix);
        drop(hoerer);
        let _ = fs::remove_file(&sock);
        ergebnis
    }

    fn kanarien_fahren(&self, argv: &[String], merkmal: &str, gegen: &str) -> Result<(), Fehler> {
        let mut kind = self
            .befehl_fuer(argv)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Fehler::Kanarie("the canary does not start"))?;
        let Some(aus) = kind.stdout.take() else {
            beenden(&mut kind, std::time::Duration::ZERO);
            return Err(Fehler::Kanarie("the canary does not start"));
        };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut zeile = String::new();
            // one line of at most 256 bytes, so a canary cannot make the starter read without end
            let _ = BufReader::new(aus.take(256)).read_line(&mut zeile);
            let _ = tx.send(zeile);
        });
        let urteil = match rx.recv_timeout(KANARIE_FRIST) {
            Ok(zeile) => kanarien_urteilen(&zeile).and_then(|()| {
                let pid = kind.id();
                merkmal_urteilen(
                    sys::im_sandkasten(pid),
                    sys::schreiben_gesperrt(pid, merkmal),
                    sys::schreiben_gesperrt(pid, gegen),
                )
            }),
            Err(_) => Err(Fehler::Kanarie(
                "no answer of the canaries within the time limit",
            )),
        };
        // the end of standard input lets the canary end
        drop(kind.stdin.take());
        beenden(&mut kind, KANARIE_FRIST);
        urteil
    }
}

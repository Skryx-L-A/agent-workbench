//! The MCP hub of a session (contract `dienst`, Nachtrag 18.12.2026 "MCP-Hub je Sitzung", DI-H; contract `mcp-hub`, sections 2 and 9).
//!
//! At the start of a session the service makes `<ordner>/<sitzung>` (0700) with `start.json` of the hub (RFC 8785, 0600) and starts the
//! user unit `werkbank-mcp-hub@<sitzung>.socket`. The child `lauf` gets the pair `--mcp-hub <ordner>/<sitzung>/mcp.sock`; the enclosure
//! binds only that socket. Every failure is fail closed: the session starts without MCP tools, with one line in the operating log, and
//! never with a direct server. At the end ([`Hub`] dropped) the service stops both units and removes the folder; `stand` stays.
//!
//! Linux only: under macOS and Windows [`starten`] never starts a hub. `systemctl` stands behind [`Einheit`]; the tests give a stand-in.

use std::path::PathBuf;

/// The places of `lauf.mcp_hub` of the start file of the service (point 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubOrt {
    /// The folder of the hub folders, `%t/werkbank/hub` of the units.
    pub ordner: PathBuf,
    /// The folder of the pins of the hub; it stays across sessions.
    pub stand: PathBuf,
    /// The configuration of the key holder, `halter.json`.
    pub halter: PathBuf,
}

#[cfg(unix)]
pub use unix::*;

#[cfg(unix)]
mod unix {
    use std::ffi::CString;
    use std::io::{Read, Write};
    use std::os::fd::AsFd;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use rustix::fs::{AtFlags, Mode, OFlags, openat, unlinkat};
    use serde_json::{Value, json};

    use super::HubOrt;

    /// The most servers of one hub (contract `mcp-hub`, section 2).
    pub const SERVER_MAX: usize = 16;
    /// The largest `halter.json` the service reads.
    pub const HALTER_MAX: u64 = 1_048_576;
    /// The deadline of one call of `systemctl`.
    pub const STEUER_FRIST: Duration = Duration::from_secs(10);
    /// The name of the start file in the folder of the hub.
    pub const STARTDATEI: &str = "start.json";
    /// The name of the socket in the folder of the hub (`ListenStream` of the socket unit).
    pub const SOCKET: &str = "mcp.sock";
    /// The option of the child `lauf` that names the socket (point 3.8).
    pub const OPTION: &str = "--mcp-hub";

    /// The codes of point 4 and 5.
    pub mod code {
        /// Step 1: `halter.json` missing, no plain entry, too large or outside the form.
        pub const HALTER: &str = "dienst.hub_halter";
        /// Step 2: a server outside the form or more than 16.
        pub const SERVER: &str = "dienst.hub_server";
        /// Step 3: no pseudonym of the person.
        pub const PERSON: &str = "dienst.hub_person";
        /// Step 4: the folder `stand`.
        pub const STAND: &str = "dienst.hub_stand";
        /// Steps 5 and 6: the folder of the hub or its start file.
        pub const ORDNER: &str = "dienst.hub_ordner";
        /// Step 7: `systemctl` failed.
        pub const EINHEIT: &str = "dienst.hub_einheit";
        /// Point 5: stopping failed.
        pub const STOPP: &str = "dienst.hub_stopp";
    }

    /// The control of the units of a session's hub: `systemctl` in the delivered build, a stand-in in the tests.
    pub trait Einheit: Send + Sync {
        /// Starts `werkbank-mcp-hub@<sitzung>.socket`; `true` only once the socket unit runs.
        fn starten(&self, ordner: &Path, sitzung: &str) -> bool;
        /// Stops the socket unit and the service unit of the session; `true` when both stopped.
        fn stoppen(&self, ordner: &Path, sitzung: &str) -> bool;
    }

    /// `systemctl --user` (point 3.7): `/usr/bin/systemctl`, an empty environment except `XDG_RUNTIME_DIR` and `PATH`, deadline
    /// [`STEUER_FRIST`], then SIGKILL.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct Systemctl;

    impl Systemctl {
        fn rufen(args: &[String]) -> bool {
            let uid = rustix::process::geteuid().as_raw();
            let kind = Command::new("/usr/bin/systemctl")
                .arg("--user")
                .args(args)
                .env_clear()
                .env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"))
                .env("PATH", "/usr/bin:/bin")
                .current_dir("/")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            let Ok(mut kind) = kind else {
                return false;
            };
            let ende = Instant::now() + STEUER_FRIST;
            loop {
                match kind.try_wait() {
                    Ok(Some(status)) => return status.success(),
                    Ok(None) if Instant::now() < ende => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    _ => {
                        let _ = kind.kill();
                        let _ = kind.wait();
                        return false;
                    }
                }
            }
        }
    }

    impl Einheit for Systemctl {
        fn starten(&self, _ordner: &Path, sitzung: &str) -> bool {
            Self::rufen(&[
                "start".to_owned(),
                format!("werkbank-mcp-hub@{sitzung}.socket"),
            ])
        }

        fn stoppen(&self, _ordner: &Path, sitzung: &str) -> bool {
            Self::rufen(&[
                "stop".to_owned(),
                format!("werkbank-mcp-hub@{sitzung}.socket"),
                format!("werkbank-mcp-hub@{sitzung}.service"),
            ])
        }
    }

    /// The running hub of a session. Dropping it stops the units and removes the folder of the hub (point 5).
    pub struct Hub {
        sitzung: String,
        ordner: PathBuf,
        einheit: Arc<dyn Einheit>,
    }

    impl std::fmt::Debug for Hub {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Hub")
                .field("sitzung", &self.sitzung)
                .field("ordner", &self.ordner)
                .finish_non_exhaustive()
        }
    }

    impl Hub {
        /// The socket of the hub, `<ordner>/<sitzung>/mcp.sock`: the value of `--mcp-hub`.
        #[must_use]
        pub fn socket(&self) -> PathBuf {
            self.ordner.join(&self.sitzung).join(SOCKET)
        }
    }

    impl Drop for Hub {
        fn drop(&mut self) {
            if !self.einheit.stoppen(&self.ordner, &self.sitzung) {
                protokoll(&self.sitzung, code::STOPP);
            }
            raeumen(&self.ordner, &self.sitzung);
        }
    }

    /// The line of the operating log (point 4): no path, no server, no text of the system.
    pub fn protokoll(sitzung: &str, code: &str) {
        let mut e = std::io::stderr().lock();
        let _ = writeln!(e, "wb-dienst: mcp-hub {sitzung} {code}");
    }

    /// `^[a-z0-9][a-z0-9._-]{0,63}$` (contract `mcp-hub`, section 2).
    fn ist_kennung(t: &str) -> bool {
        let b = t.as_bytes();
        !b.is_empty()
            && b.len() <= 64
            && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
            && b.iter().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(*c, b'.' | b'_' | b'-')
            })
    }

    /// Step 1: the keys of `server` of `halter.json`. A plain file, no link, at most [`HALTER_MAX`] bytes, a JSON object with the object
    /// `server`.
    fn halter_server(pfad: &Path) -> Result<Vec<String>, &'static str> {
        let m = std::fs::symlink_metadata(pfad).map_err(|_| code::HALTER)?;
        if !m.file_type().is_file() || m.len() > HALTER_MAX {
            return Err(code::HALTER);
        }
        let mut bytes = Vec::new();
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(nofollow())
            .open(pfad)
            .map_err(|_| code::HALTER)?
            .take(HALTER_MAX + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| code::HALTER)?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > HALTER_MAX {
            return Err(code::HALTER);
        }
        let v: Value = serde_json::from_slice(&bytes).map_err(|_| code::HALTER)?;
        let server = v
            .as_object()
            .and_then(|o| o.get("server"))
            .and_then(Value::as_object)
            .ok_or(code::HALTER)?;
        Ok(server.keys().cloned().collect())
    }

    /// `O_NOFOLLOW` as the flags of `custom_flags`.
    fn nofollow() -> i32 {
        i32::try_from(OFlags::NOFOLLOW.bits()).unwrap_or(0)
    }

    /// Step 2: the servers of the session, the intersection in the order of `mcp`. `Ok(empty)`: no hub, no code.
    ///
    /// # Errors
    /// [`code::SERVER`] for a server outside the form or more than [`SERVER_MAX`].
    pub fn server_waehlen(mcp: &[String], halter: &[String]) -> Result<Vec<String>, &'static str> {
        let liste: Vec<String> = mcp.iter().filter(|s| halter.contains(s)).cloned().collect();
        if liste.len() > SERVER_MAX || liste.iter().any(|s| !ist_kennung(s) || s.contains("__")) {
            return Err(code::SERVER);
        }
        Ok(liste)
    }

    /// Step 4: `stand` exists as a folder of the own account with mode exactly 0700, or is made so (the last segment only).
    fn stand_sichern(stand: &Path, uid: u32) -> Result<(), &'static str> {
        if std::fs::symlink_metadata(stand).is_err() {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(stand)
                .map_err(|_| code::STAND)?;
        }
        let m = std::fs::symlink_metadata(stand).map_err(|_| code::STAND)?;
        if m.file_type().is_dir() && m.uid() == uid && m.mode() & 0o7777 == 0o700 {
            Ok(())
        } else {
            Err(code::STAND)
        }
    }

    /// The bytes of `start.json` (point 3.6): RFC 8785 after contract `mcp-hub`, section 2.
    ///
    /// # Errors
    /// The values do not make canonical JSON (a path that is not UTF-8).
    pub fn startdatei(
        sitzung: &str,
        person: &str,
        server: &[String],
        stand: &Path,
        stelle: (&Path, u32),
    ) -> Result<Vec<u8>, &'static str> {
        let text = |p: &Path| p.to_str().map(str::to_owned).ok_or(code::ORDNER);
        let v = json!({
            "fassung": 1,
            "sitzung": sitzung,
            "lauf": sitzung,
            "person": person,
            "server": server,
            "stand": text(stand)?,
            "stelle": {"ordner": text(stelle.0)?, "uid": stelle.1},
        });
        formate::kette::kanonisch(&v)
            .map(String::into_bytes)
            .map_err(|_| code::ORDNER)
    }

    /// Steps 5 and 6: `<ordner>` (the last segment, 0700, when missing), then `<ordner>/<sitzung>` made anew with 0700 and the start
    /// file, 0600, exclusive. An existing entry `<ordner>/<sitzung>` is never taken over and stays.
    fn ordner_anlegen(
        ordner: &Path,
        sitzung: &str,
        inhalt: &[u8],
        uid: u32,
    ) -> Result<(), &'static str> {
        let f = code::ORDNER;
        if std::fs::symlink_metadata(ordner).is_err() {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(ordner)
                .map_err(|_| f)?;
        }
        let m = std::fs::symlink_metadata(ordner).map_err(|_| f)?;
        if !m.file_type().is_dir() || m.uid() != uid || m.mode() & 0o022 != 0 {
            return Err(f);
        }
        let eigen = ordner.join(sitzung);
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&eigen)
            .map_err(|_| f)?;
        let schreiben = || -> std::io::Result<()> {
            std::fs::set_permissions(&eigen, std::fs::Permissions::from_mode(0o700))?;
            let mut d = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(nofollow())
                .open(eigen.join(STARTDATEI))?;
            d.write_all(inhalt)?;
            d.sync_all()
        };
        if schreiben().is_err() {
            raeumen(ordner, sitzung);
            return Err(f);
        }
        Ok(())
    }

    /// Point 5: removes `start.json` and `mcp.sock` in `<ordner>/<sitzung>` and then the folder, all relative to the opened `<ordner>`,
    /// without following a link. Any other entry keeps the folder.
    pub fn raeumen(ordner: &Path, sitzung: &str) {
        if !ist_kennung(sitzung) {
            return;
        }
        let Ok(wurzel) = openat(
            rustix::fs::CWD,
            ordner,
            crate::loeschen::ORDNER_OFFEN,
            Mode::empty(),
        ) else {
            return;
        };
        let Ok(name) = CString::new(sitzung) else {
            return;
        };
        let Ok(eigen) = openat(
            wurzel.as_fd(),
            &name,
            crate::loeschen::ORDNER_OFFEN,
            Mode::empty(),
        ) else {
            return;
        };
        for datei in [STARTDATEI, SOCKET] {
            if let Ok(c) = CString::new(datei) {
                let _ = unlinkat(eigen.as_fd(), &c, AtFlags::empty());
            }
        }
        let _ = unlinkat(wurzel.as_fd(), &name, AtFlags::REMOVEDIR);
    }

    /// What [`starten`] needs besides the places: the servers of `mcp` of the settings, the decision point (folder and uid) and the way to
    /// the pseudonym of the person.
    pub struct Anlass<'a> {
        /// The session, `s-<n>`.
        pub sitzung: &'a str,
        /// The names of `mcp` of the settings, in their order.
        pub mcp: Vec<String>,
        /// Folder of the sockets and expected uid of the decision point; `None` without `lauf.stelle`.
        pub stelle: Option<(PathBuf, u32)>,
    }

    /// Points 2 to 4: the hub of the session `anlass.sitzung`. `Ok(None)`: no hub wanted (no `lauf.mcp_hub`, no server in both lists, or
    /// not Linux). `Err(code)`: a step failed; everything this call made is removed again, and the caller writes the line of the log.
    ///
    /// # Errors
    /// The code of the step that failed (point 4).
    pub fn starten(
        ort: Option<&HubOrt>,
        anlass: &Anlass<'_>,
        person: &dyn Fn() -> Option<String>,
        einheit: &Arc<dyn Einheit>,
    ) -> Result<Option<Hub>, &'static str> {
        let Some(ort) = ort.filter(|_| cfg!(target_os = "linux")) else {
            return Ok(None);
        };
        if anlass.mcp.is_empty() {
            return Ok(None);
        }
        let halter = halter_server(&ort.halter)?;
        let server = server_waehlen(&anlass.mcp, &halter)?;
        if server.is_empty() {
            return Ok(None);
        }
        let stelle = anlass.stelle.clone().ok_or(code::PERSON)?;
        let person = person().ok_or(code::PERSON)?;
        let uid = rustix::process::geteuid().as_raw();
        stand_sichern(&ort.stand, uid)?;
        let inhalt = startdatei(
            anlass.sitzung,
            &person,
            &server,
            &ort.stand,
            (&stelle.0, stelle.1),
        )?;
        ordner_anlegen(&ort.ordner, anlass.sitzung, &inhalt, uid)?;
        let hub = Hub {
            sitzung: anlass.sitzung.to_owned(),
            ordner: ort.ordner.clone(),
            einheit: Arc::clone(einheit),
        };
        if !einheit.starten(&ort.ordner, anlass.sitzung) {
            // dropping stops whatever may have started and removes the folder
            drop(hub);
            return Err(code::EINHEIT);
        }
        Ok(Some(hub))
    }
}

#[cfg(all(test, unix))]
mod tests;

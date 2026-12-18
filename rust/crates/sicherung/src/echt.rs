//! The real system below the commands. Linux after section 7.1; under Windows the build of this version has no system yet and
//! every command ends with `sich.intern` before it reads or writes anything (fail closed; the restore folder of section 20 and
//! the classes of `winsys` follow).

use crate::Code;
use crate::umgebung::Umgebung;

/// The system of this machine.
///
/// # Errors
/// [`Code::Intern`] on a system this version does not serve.
pub fn umgebung() -> Result<Box<dyn Umgebung>, Code> {
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(linux::Linux))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(Code::Intern)
    }
}

/// Reads `sicherung.ziel` and `sicherung.aufbewahrung` from `werte` of the company settings (section 12; OPEN 14).
///
/// # Errors
/// [`Code::Einstellung`] for a form outside section 12.
#[allow(
    clippy::many_single_char_names,
    reason = "f is the code, w, s, k, v and n the values read"
)]
pub fn einstellungen_lesen(
    werte: Option<&serde_json::Value>,
    system: &str,
) -> Result<crate::umgebung::Einstellungen, Code> {
    use crate::umgebung::{Aufbewahrung, Einstellungen};
    use serde_json::Value;
    let f = Code::Einstellung;
    let Some(w) = werte else {
        return Ok(Einstellungen::default());
    };
    let w = w.as_object().ok_or(f)?;
    for k in w.keys() {
        if k.starts_with("sicherung.") && k != "sicherung.ziel" && k != "sicherung.aufbewahrung" {
            return Err(f);
        }
    }
    let ziel = match w.get("sicherung.ziel") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let gut = !s.is_empty()
                && s.len() <= 4096
                && !s.chars().any(char::is_control)
                && !s.split(['/', '\\']).any(|t| t == "..")
                && if system == "windows" {
                    let b = s.as_bytes();
                    s.starts_with("\\\\")
                        || (b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\")
                } else {
                    s.starts_with('/')
                };
            if !gut {
                return Err(f);
            }
            Some(std::path::PathBuf::from(s))
        }
        Some(_) => return Err(f),
    };
    let aufbewahrung = match w.get("sicherung.aufbewahrung") {
        None | Some(Value::Null) => None,
        Some(Value::Object(o)) if o.len() == 1 => {
            let (k, v) = o.iter().next().ok_or(f)?;
            let n = v.as_u64().ok_or(f)?;
            match k.as_str() {
                "anzahl" if (1..=1000).contains(&n) => {
                    Some(Aufbewahrung::Anzahl(u32::try_from(n).map_err(|_| f)?))
                }
                "tage" if (1..=3650).contains(&n) => {
                    Some(Aufbewahrung::Tage(u32::try_from(n).map_err(|_| f)?))
                }
                _ => return Err(f),
            }
        }
        Some(_) => return Err(f),
    };
    Ok(Einstellungen { ziel, aufbewahrung })
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    use crate::Code;
    use crate::liste::{Eigner, Klasse, Regel, Wurzel};
    use crate::umgebung::{Einstellungen, Umgebung};

    /// Linux after section 7.1.
    pub struct Linux;

    struct Konto {
        name: String,
        uid: u32,
        gid: u32,
        heim: PathBuf,
    }

    fn konten() -> Vec<Konto> {
        let Ok(t) = fs::read_to_string("/etc/passwd") else {
            return Vec::new();
        };
        t.lines()
            .filter_map(|z| {
                let f: Vec<&str> = z.split(':').collect();
                (f.len() >= 7).then_some(())?;
                Some(Konto {
                    name: f[0].to_owned(),
                    uid: f[2].parse().ok()?,
                    gid: f[3].parse().ok()?,
                    heim: PathBuf::from(f[5]),
                })
            })
            .collect()
    }

    fn gruppe(name: &str) -> Option<u32> {
        let t = fs::read_to_string("/etc/group").ok()?;
        t.lines().find_map(|z| {
            let f: Vec<&str> = z.split(':').collect();
            (f.len() >= 3 && f[0] == name)
                .then(|| f[2].parse().ok())
                .flatten()
        })
    }

    fn ids(e: Eigner, person: Option<&str>, gruppe_von: bool) -> Option<u32> {
        match e {
            Eigner::Name(n) => {
                if gruppe_von {
                    gruppe(n)
                } else {
                    konten().into_iter().find(|k| k.name == n).map(|k| k.uid)
                }
            }
            Eigner::Person => {
                let k = konten()
                    .into_iter()
                    .find(|k| Some(k.name.as_str()) == person)?;
                Some(if gruppe_von { k.gid } else { k.uid })
            }
        }
    }

    fn soll(regel: Regel, person: Option<&str>, ordner: bool) -> Option<(u32, u32, u32)> {
        let Regel::Unix {
            eigner,
            gruppe,
            datei,
            ordner: om,
        } = regel
        else {
            return None;
        };
        Some((
            ids(eigner, person, false)?,
            ids(gruppe, person, true)?,
            if ordner { om } else { datei },
        ))
    }

    fn setzen(pfad: &Path, uid: u32, gid: u32, modus: u32) -> Result<(), Code> {
        let m = fs::symlink_metadata(pfad).map_err(|_| Code::Rechte)?;
        if m.file_type().is_symlink() {
            return Err(Code::Rechte);
        }
        std::os::unix::fs::chown(pfad, Some(uid), Some(gid)).map_err(|_| Code::Rechte)?;
        fs::set_permissions(pfad, fs::Permissions::from_mode(modus)).map_err(|_| Code::Rechte)
    }

    fn ist(pfad: &Path, uid: u32, gid: u32, modus: u32, ordner: bool) -> bool {
        fs::symlink_metadata(pfad).is_ok_and(|m| {
            m.uid() == uid && m.gid() == gid && m.mode() & 0o7777 == modus && m.is_dir() == ordner
        })
    }

    /// The names of the running programs (`/proc/<pid>/exe`).
    fn programme() -> Vec<PathBuf> {
        let Ok(it) = fs::read_dir("/proc") else {
            return Vec::new();
        };
        it.filter_map(Result::ok)
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
            })
            .filter_map(|e| fs::read_link(e.path().join("exe")).ok())
            .collect()
    }

    impl Umgebung for Linux {
        fn system(&self) -> &'static str {
            "linux"
        }

        fn produkt(&self) -> String {
            format!("werkbank {}", env!("CARGO_PKG_VERSION"))
        }

        fn jetzt_ms(&self) -> u64 {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        }

        fn zufall(&self, puffer: &mut [u8]) -> Result<(), Code> {
            getrandom::fill(puffer).map_err(|_| Code::Intern)
        }

        fn erhoeht(&self) -> bool {
            // The effective uid is the second field of `Uid:` in `/proc/self/status`.
            fs::read_to_string("/proc/self/status").is_ok_and(|t| {
                t.lines()
                    .find_map(|z| z.strip_prefix("Uid:"))
                    .and_then(|r| r.split_whitespace().nth(1).map(|e| e == "0"))
                    .unwrap_or(false)
            })
        }

        fn liste(&self) -> Vec<Wurzel> {
            crate::liste::linux()
        }

        fn ort(&self, w: &Wurzel, person: Option<&str>) -> Option<PathBuf> {
            let p = match (w.name, person) {
                ("system.firmenvorgabe", None) => PathBuf::from("/etc/werkbank/vorgabe"),
                ("system.routen" | "system.halter_konfig", None) => PathBuf::from("/etc/werkbank"),
                ("system.halter_geheim", None) => PathBuf::from("/var/lib/wb-halter/geheim"),
                ("system.anker_stamm", None) => PathBuf::from("/etc/werkbank/anker"),
                ("system.anker_protokoll", None) => {
                    PathBuf::from("/var/lib/werkbank-anker/protokoll")
                }
                ("person.daten", Some(n)) => Path::new("/var/lib/werkbank").join(n),
                ("person.halter", Some(n)) => konten()
                    .into_iter()
                    .find(|k| k.name == n)?
                    .heim
                    .join(".local/state/agent-workbench/halter"),
                _ => return None,
            };
            Some(p)
        }

        fn personen(&self, _w: &Wurzel) -> Vec<String> {
            let mut aus: Vec<String> = konten()
                .into_iter()
                .filter(|k| {
                    fs::symlink_metadata(Path::new("/var/lib/werkbank").join(&k.name))
                        .is_ok_and(|m| m.is_dir() && m.uid() == k.uid)
                })
                .map(|k| k.name)
                .filter(|n| crate::manifest::person_gueltig(n))
                .collect();
            aus.sort();
            aus.dedup();
            aus
        }

        fn schluessel_ordner(&self) -> PathBuf {
            PathBuf::from("/etc/werkbank/sicherung")
        }

        fn schluessel_rechte_ok(&self, datei: &Path) -> bool {
            ist(datei, 0, 0, 0o600, false)
                && datei.parent().is_some_and(|o| ist(o, 0, 0, 0o700, true))
        }

        fn schluessel_rechte_setzen(&self, pfad: &Path, ordner: bool) -> Result<(), Code> {
            setzen(pfad, 0, 0, if ordner { 0o700 } else { 0o600 }).map_err(|_| Code::Intern)
        }

        fn einstellungen(&self) -> Result<Einstellungen, Code> {
            let pfad = Path::new("/etc/werkbank/vorgabe/firmenvorgabe.json");
            let Ok(b) = fs::read(pfad) else {
                return Ok(Einstellungen::default());
            };
            let v: serde_json::Value = serde_json::from_slice(&b).map_err(|_| Code::Einstellung)?;
            super::einstellungen_lesen(v.get("werte"), "linux")
        }

        fn gesperrt(&self) -> Vec<PathBuf> {
            [
                "/var/lib/werkbank",
                "/var/lib/werkbank-agenten",
                "/run",
                "/etc/werkbank",
                "/usr/lib/werkbank",
            ]
            .iter()
            .map(PathBuf::from)
            .collect()
        }

        fn pruefziel_vorgabe(&self) -> PathBuf {
            PathBuf::from("/var/lib/werkbank-pruefziel")
        }

        fn quarantaene(&self) -> PathBuf {
            PathBuf::from("/var/lib/werkbank-quarantaene")
        }

        fn stelle_ohne_ort(&self) -> bool {
            let einheit = [
                "/etc/systemd/system",
                "/usr/lib/systemd/system",
                "/usr/lib/systemd/user",
            ]
            .iter()
            .any(|o| Path::new(o).join("werkbank-stelle.service").exists());
            einheit
                || programme()
                    .iter()
                    .any(|p| p.file_name().is_some_and(|n| n == "werkbank-stelle"))
        }

        fn betrieb_laeuft(&self) -> bool {
            let selbst = std::env::current_exe().ok();
            programme()
                .iter()
                .any(|p| p.starts_with("/usr/lib/werkbank") && Some(p) != selbst.as_ref())
        }

        fn rechte_setzen(
            &self,
            pfad: &Path,
            regel: Regel,
            person: Option<&str>,
            ordner: bool,
        ) -> Result<(), Code> {
            let (u, g, m) = soll(regel, person, ordner).ok_or(Code::Rechte)?;
            setzen(pfad, u, g, m)
        }

        fn rechte_pruefen(
            &self,
            pfad: &Path,
            regel: Regel,
            person: Option<&str>,
            ordner: bool,
        ) -> bool {
            soll(regel, person, ordner).is_some_and(|(u, g, m)| ist(pfad, u, g, m, ordner))
        }

        fn rechte_verwaltung(&self, pfad: &Path, ordner: bool) -> Result<(), Code> {
            setzen(pfad, 0, 0, if ordner { 0o700 } else { 0o600 }).map_err(|_| Code::Intern)
        }

        fn rueckspiel_ablegen(
            &self,
            _: Klasse,
            _: Option<&str>,
            _: &[(String, Vec<u8>)],
        ) -> Result<(), Code> {
            Err(Code::Intern)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::umgebung::Aufbewahrung;
    use serde_json::json;

    // Section 7.3: under Windows (and every system but Linux) the commands end with `sich.intern` before any read (fail closed).
    #[test]
    fn umgebung_nur_unter_linux() {
        let r = umgebung();
        if cfg!(target_os = "linux") {
            assert!(r.is_ok());
        } else {
            assert_eq!(r.err(), Some(Code::Intern));
        }
    }

    #[test]
    fn einstellungen() {
        let e = einstellungen_lesen(
            Some(&json!({"sicherung.ziel": "/mnt/s", "sicherung.aufbewahrung": {"anzahl": 3}})),
            "linux",
        );
        assert_eq!(
            e.as_ref().map(|e| e.aufbewahrung),
            Ok(Some(Aufbewahrung::Anzahl(3)))
        );
        for bad in [
            json!({"sicherung.ziel": "rel"}),
            json!({"sicherung.ziel": "/a/../b"}),
            json!({"sicherung.ziel": 5}),
            json!({"sicherung.aufbewahrung": {"anzahl": 0}}),
            json!({"sicherung.aufbewahrung": {"tage": 3651}}),
            json!({"sicherung.aufbewahrung": {"anzahl": 1, "tage": 1}}),
            json!({"sicherung.verschluesselung": false}),
        ] {
            assert_eq!(
                einstellungen_lesen(Some(&bad), "linux"),
                Err(Code::Einstellung),
                "{bad}"
            );
        }
        assert!(einstellungen_lesen(Some(&json!({"sicherung.ziel": "D:\\s"})), "windows").is_ok());
        assert!(einstellungen_lesen(None, "linux").is_ok_and(|e| e.ziel.is_none()));
    }
}

//! The start of the service part (contract 8, section 17a.10, point 3; decision e), steps 1 to 3 against the trait [`System`]:
//! under Windows the calls of `winsys` and `peerkanal`, in the tests a stand-in. So the order and every exit code are tested on
//! every machine. Before them stand `dllsuche::haerten` (exit 5, in `main`), `starten_frei` of the frame (exit 69 without the
//! service control manager), stage 0 and the core image step (exits 78 and 5, `anlauf::anfang_windows`); after them step 4, the
//! pipe over `peerkanal` (exit 74), and `SERVICE_RUNNING`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::OPTION;
use super::regeln::{self, Gelesen, Regeln};
use super::verbindung::HalterLage;
use crate::anlauf;

/// A failed step of the start; each has its line `<code>: <grund>` and its exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startfehler {
    /// A code shared with the other starts of the program (`mw.aufruf`, `mw.halter_fehlt`, `mw.socket_belegt`, …).
    Allgemein(anlauf::Startfehler),
    /// Step 2: `halter.json` is missing, unreadable, without its form, its folder or list is not as at the holder, `rollen.bruecke`
    /// does not give the own SID, or `konten` has more than 64 entries (point 8).
    HalterKonfig,
}

impl Startfehler {
    /// The code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Allgemein(f) => f.code(),
            Self::HalterKonfig => "mw.halter_konfig",
        }
    }

    /// The fixed reason, ASCII.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Self::Allgemein(f) => f.grund(),
            Self::HalterKonfig => "halter.json ungueltig",
        }
    }

    /// The exit of the program and the service-specific code of the service.
    #[must_use]
    pub fn exit(self) -> u8 {
        match self {
            Self::Allgemein(f) => f.exit(),
            Self::HalterKonfig => 78,
        }
    }

    /// The line on stderr and in the event, without LF.
    #[must_use]
    pub fn zeile(self) -> String {
        format!("{}: {}", self.code(), self.grund())
    }
}

/// The line of the start form (point 3): a warning, no stop.
pub const UNKONFIGURIERT: &str = "mw.unkonfiguriert: Startkonfiguration, bedient niemanden";

/// A failed call of the system at the start; the step names its exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Systemfehler;

/// The calls of the system the start needs.
pub trait System {
    /// The SID of the own account.
    ///
    /// # Errors
    /// [`Systemfehler`] for any error.
    fn eigene_sid(&self) -> Result<String, Systemfehler>;
    /// The SID of the account `name`.
    fn konto_sid(&self, name: &str) -> Option<String>;
    /// `halter.json` after the checks of the holder (the level above, the folder and the file kept by the administrators) with
    /// the own SID as its reader: at most `max` + 1 bytes.
    ///
    /// # Errors
    /// [`Systemfehler`] for every breach.
    fn halter_json(&self, eigen: &str, max: usize) -> Result<Vec<u8>, Systemfehler>;
    /// Step 3: opens `\\.\pipe\wb-halter`, checks its owner against the SID of `NT SERVICE\wb-halter`, closes it.
    ///
    /// # Errors
    /// [`HalterLage`].
    fn halter_pruefen(&self) -> Result<(), HalterLage>;
}

/// What the start hands on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bereit {
    /// Step 4 and the pipe for the accounts of `regeln`.
    Pipe {
        /// The own SID.
        eigen: String,
        /// The rules of `halter.json`.
        regeln: Regeln,
    },
    /// The start form: `SERVICE_RUNNING` without a pipe, the line [`UNKONFIGURIERT`].
    Startform,
}

/// Step 1, the call: exactly `--dienstteil` and nothing else (point 3); every other call is `mw.aufruf`.
///
/// # Errors
/// `mw.aufruf`.
pub fn aufruf(args: &[OsString]) -> Result<(), Startfehler> {
    if args.len() == 1 && args[0] == OPTION {
        Ok(())
    } else {
        Err(Startfehler::Allgemein(anlauf::Startfehler::Aufruf))
    }
}

/// The places below `%ProgramData%` (holder contract, section 2.2a): `agent-workbench\halter\halter.json`.
#[must_use]
pub fn halter_json_pfad(programmdaten: &Path) -> PathBuf {
    programmdaten
        .join("agent-workbench")
        .join("halter")
        .join("halter.json")
}

/// Steps 2, 2a and 3 in their order: the own SID (else `mw.intern`), `halter.json` (`mw.halter_konfig`), the start form, then the
/// pipe of the holder (`mw.halter_fehlt` 75, `mw.halter_unecht` 78). The start form does not look at the holder: the
/// installation makes the service before the first account.
///
/// # Errors
/// The [`Startfehler`] of the first failed step.
pub fn starten(sys: &impl System) -> Result<Bereit, Startfehler> {
    let eigen = sys
        .eigene_sid()
        .map_err(|Systemfehler| Startfehler::Allgemein(anlauf::Startfehler::Intern))?;
    let bytes = sys
        .halter_json(&eigen, regeln::GROESSE_MAX)
        .map_err(|Systemfehler| Startfehler::HalterKonfig)?;
    let regeln = match regeln::lesen(&bytes, &eigen, |n| sys.konto_sid(n)) {
        Ok(Gelesen::Dienst(r)) => r,
        Ok(Gelesen::Startform) => return Ok(Bereit::Startform),
        Err(regeln::Ungueltig) => return Err(Startfehler::HalterKonfig),
    };
    sys.halter_pruefen().map_err(|l| {
        Startfehler::Allgemein(match l {
            HalterLage::Fehlt => anlauf::Startfehler::HalterFehlt,
            HalterLage::Unecht => anlauf::Startfehler::HalterUnecht,
        })
    })?;
    Ok(Bereit::Pipe { eigen, regeln })
}

/// Step 4 without the system: a code of `peerkanal` (`Server::anlegen`) to the error of the start. A taken name and a failed
/// creation of the first instance are `mw.socket_belegt` (74); settings the library refuses are `mw.intern` (70).
#[must_use]
pub fn pipe_fehler(code: &str) -> Startfehler {
    Startfehler::Allgemein(match code {
        "pk.name_belegt" | "pk.anlegen_fehlgeschlagen" => anlauf::Startfehler::SocketBelegt,
        _ => anlauf::Startfehler::Intern,
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const EIGEN: &str = "S-1-5-80-1-2-3-4-5";
    const GUT: &str = r#"{"fassung":1,"konten":{"S-1-5-21-1000-1000-1000-1001":{"person":null}},"rollen":{"bruecke":"NT SERVICE\\wb-modellweg"},"ziele":{"a.example":{"pfade":["GET /models"]}},"server":{},"kids":{}}"#;

    struct Attrappe {
        eigen: Result<String, Systemfehler>,
        datei: Result<Vec<u8>, Systemfehler>,
        halter: Result<(), HalterLage>,
        log: RefCell<Vec<&'static str>>,
    }

    impl Attrappe {
        fn neu() -> Self {
            Self {
                eigen: Ok(EIGEN.to_owned()),
                datei: Ok(GUT.as_bytes().to_vec()),
                halter: Ok(()),
                log: RefCell::new(Vec::new()),
            }
        }
    }

    impl System for Attrappe {
        fn eigene_sid(&self) -> Result<String, Systemfehler> {
            self.log.borrow_mut().push("sid");
            self.eigen.clone()
        }
        fn konto_sid(&self, name: &str) -> Option<String> {
            (name == r"NT SERVICE\wb-modellweg").then(|| EIGEN.to_owned())
        }
        fn halter_json(&self, eigen: &str, max: usize) -> Result<Vec<u8>, Systemfehler> {
            assert_eq!((eigen, max), (EIGEN, regeln::GROESSE_MAX));
            self.log.borrow_mut().push("json");
            self.datei.clone()
        }
        fn halter_pruefen(&self) -> Result<(), HalterLage> {
            self.log.borrow_mut().push("halter");
            self.halter
        }
    }

    fn exit(r: Result<Bereit, Startfehler>) -> (u8, String) {
        let f = r.expect_err("Fehler erwartet");
        (f.exit(), f.zeile())
    }

    #[test]
    fn guter_start_in_der_reihenfolge() {
        let a = Attrappe::neu();
        let b = starten(&a).expect("gut");
        assert!(
            matches!(b, Bereit::Pipe { ref eigen, ref regeln } if eigen == EIGEN && regeln.konten.len() == 1)
        );
        assert_eq!(*a.log.borrow(), ["sid", "json", "halter"]);
    }

    #[test]
    fn jeder_schritt_mit_seinem_exit() {
        let mut a = Attrappe::neu();
        a.eigen = Err(Systemfehler);
        assert_eq!(
            exit(starten(&a)),
            (70, "mw.intern: interner Fehler".to_owned())
        );
        assert_eq!(*a.log.borrow(), ["sid"]);
        let mut a = Attrappe::neu();
        a.datei = Err(Systemfehler);
        assert_eq!(
            exit(starten(&a)),
            (78, "mw.halter_konfig: halter.json ungueltig".to_owned())
        );
        let mut a = Attrappe::neu();
        a.datei = Ok(GUT.replace("wb-modellweg", "wb-anders").into_bytes());
        assert_eq!(exit(starten(&a)).0, 78);
        assert_eq!(*a.log.borrow(), ["sid", "json"]);
        let mut a = Attrappe::neu();
        a.halter = Err(HalterLage::Fehlt);
        assert_eq!(
            exit(starten(&a)),
            (75, "mw.halter_fehlt: Halter nicht erreichbar".to_owned())
        );
        let mut a = Attrappe::neu();
        a.halter = Err(HalterLage::Unecht);
        assert_eq!(
            exit(starten(&a)),
            (78, "mw.halter_unecht: Halter nicht echt".to_owned())
        );
    }

    #[test]
    fn startform_ohne_halter() {
        let mut a = Attrappe::neu();
        a.datei = Ok(
            br#"{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}"#.to_vec(),
        );
        a.halter = Err(HalterLage::Fehlt);
        assert_eq!(starten(&a), Ok(Bereit::Startform));
        assert_eq!(*a.log.borrow(), ["sid", "json"]);
    }

    #[test]
    fn aufruf_und_pipe() {
        assert!(aufruf(&[OsString::from("--dienstteil")]).is_ok());
        for falsch in [
            vec![],
            vec!["--dienstteil", "x"],
            vec!["--Dienstteil"],
            vec!["x", "--dienstteil"],
        ] {
            let args: Vec<OsString> = falsch.iter().map(OsString::from).collect();
            assert_eq!(
                aufruf(&args).map_err(|f| (f.exit(), f.code())),
                Err((64, "mw.aufruf")),
                "{falsch:?}"
            );
        }
        assert_eq!(pipe_fehler("pk.name_belegt").exit(), 74);
        assert_eq!(
            pipe_fehler("pk.anlegen_fehlgeschlagen").code(),
            "mw.socket_belegt"
        );
        assert_eq!(pipe_fehler("pk.vorgabe_ungueltig").exit(), 70);
        let p = halter_json_pfad(Path::new("C:/ProgramData"));
        assert!(p.ends_with("agent-workbench/halter/halter.json"));
    }
}

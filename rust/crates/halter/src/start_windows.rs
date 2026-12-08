//! The start of the holder under Windows, steps 2 and 3 (contract sections 2.1, 2.2 and 2.2a): `halter.json` with the rights of
//! section 2.2a and the names of the services resolved, then the store `geheim` and the chain `protokoll` as own folders of the
//! service account. Step 0 (the core image step of `winsys`), step 1 (the call) and step 4 (the pipe over `peerkanal`) stand in
//! `main`; the part of step 4 without the system ([`erlaubte_sids`], [`pipe_fehler`]) and the start form without a pipe
//! ([`weiter`], [`startform_halten`]) stand here.
//!
//! The order runs against the trait [`System`]: under Windows [`Echt`] with the calls of `winsys`, in the tests a stand-in. So the
//! order, the mapping of every error to its exit code and each counter probe are tested on every machine. This module holds no
//! `unsafe` and no call of Win32; every call of the system goes through `winsys` (rule E1).

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use winsys::{Art, Fehler, Sid};

use crate::code::Startfehler;
use crate::konfig::{self, Konfig};
use crate::pipe::Haltesignal;
use crate::pruefung::Rolle;

/// The name of the service at the service control manager (section 2.2a, "Dienstrahmen").
pub const DIENST: &str = "wb-halter";
/// The name of the own service account; its SID is the owner of every own folder.
pub const DIENSTKONTO: &str = r"NT SERVICE\wb-halter";
/// The name of the pipe, `\\.\pipe\wb-halter` (section 2.2).
pub const PIPE: &str = "wb-halter";
/// Instances of the pipe (section 2.2, decision of the orchestrator, 01.12.2026, W4).
pub const INSTANZEN: u8 = 64;
/// The probe file of the chain (section 2.2a, "Ablage, Kette und Modellliste").
pub const PROBE: &str = ".halter-schreibprobe";

/// The places of the holder below `%ProgramData%` (section 2.2a).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orte {
    /// `%ProgramData%\agent-workbench`, the level above the folder of the holder.
    pub eltern: PathBuf,
    /// `%ProgramData%\agent-workbench\halter`.
    pub halter: PathBuf,
}

impl Orte {
    /// The places below the folder `programmdaten` (`%ProgramData%` as the system names it).
    #[must_use]
    pub fn unter(programmdaten: &Path) -> Self {
        let eltern = programmdaten.join("agent-workbench");
        let halter = eltern.join("halter");
        Self { eltern, halter }
    }

    /// `halter.json`.
    #[must_use]
    pub fn konfig(&self) -> PathBuf {
        self.halter.join("halter.json")
    }

    /// The store, `halter\geheim`.
    #[must_use]
    pub fn geheim(&self) -> PathBuf {
        self.halter.join("geheim")
    }

    /// The chain, `halter\protokoll`.
    #[must_use]
    pub fn protokoll(&self) -> PathBuf {
        self.halter.join("protokoll")
    }

    /// The model list, `halter\modellwahl` (made at its first write, not at the start).
    #[must_use]
    pub fn modellwahl(&self) -> PathBuf {
        self.halter.join("modellwahl")
    }
}

/// The calls of the system the start needs. Under Windows [`Echt`]; every error is a refusal.
pub trait System {
    /// The SID of the own account (`winsys::eigene_sid`).
    ///
    /// # Errors
    /// Any error of the system.
    fn eigene_sid(&self) -> Result<Sid, Fehler>;
    /// The SID of the account `name` (`winsys::konto_sid`).
    ///
    /// # Errors
    /// Any error of the system, also an unknown name.
    fn konto_sid(&self, name: &str) -> Result<Sid, Fehler>;
    /// The check of the level above the folder of the holder (`winsys::eltern_oeffnen`).
    ///
    /// # Errors
    /// Any breach of the rule.
    fn eltern(&self, pfad: &Path) -> Result<(), Fehler>;
    /// The check of the folder of the holder kept by the administrators with the readers `leser`
    /// (`winsys::verwaltet_oeffnen_leser`).
    ///
    /// # Errors
    /// Any breach of the rule.
    fn verwaltet_ordner(&self, pfad: &Path, leser: &[Sid]) -> Result<(), Fehler>;
    /// The bytes of a file kept by the administrators with the readers `leser`, at most `max` + 1 bytes
    /// (`winsys::verwaltet_oeffnen_leser`, then reading).
    ///
    /// # Errors
    /// Any breach of the rule or error of reading.
    fn verwaltet_lesen(&self, pfad: &Path, leser: &[Sid], max: usize) -> Result<Vec<u8>, Fehler>;
    /// The check of an own entry (`winsys::eigen_oeffnen` and `winsys::nicht_umgelenkt`).
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing entry, any other breach of the rule.
    fn eigen(&self, pfad: &Path, art: Art) -> Result<(), Fehler>;
    /// A new own entry (`winsys::eigen_anlegen`); a file is closed again at once.
    ///
    /// # Errors
    /// [`Fehler::Besteht`] for an entry that exists, any other error.
    fn anlegen(&self, pfad: &Path, art: Art) -> Result<(), Fehler>;
    /// Removes the file `pfad`.
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing file, any other error.
    fn entfernen(&self, pfad: &Path) -> Result<(), Fehler>;
    /// The names of the entries of the folder `pfad`.
    ///
    /// # Errors
    /// Any error of reading; a name that is no Unicode is [`Fehler::Form`].
    fn namen(&self, pfad: &Path) -> Result<Vec<String>, Fehler>;
}

/// The calls of `winsys`. Outside Windows each one refuses with [`Fehler::System`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Echt;

fn io_fehler(e: &std::io::Error) -> Fehler {
    if e.kind() == std::io::ErrorKind::NotFound {
        Fehler::Fehlt
    } else {
        Fehler::Os(e.raw_os_error().unwrap_or(-1))
    }
}

impl System for Echt {
    fn eigene_sid(&self) -> Result<Sid, Fehler> {
        winsys::eigene_sid()
    }

    fn konto_sid(&self, name: &str) -> Result<Sid, Fehler> {
        winsys::konto_sid(name)
    }

    fn eltern(&self, pfad: &Path) -> Result<(), Fehler> {
        winsys::eltern_oeffnen(pfad).map(drop)
    }

    fn verwaltet_ordner(&self, pfad: &Path, leser: &[Sid]) -> Result<(), Fehler> {
        winsys::verwaltet_oeffnen_leser(pfad, Art::Ordner, leser).map(drop)
    }

    fn verwaltet_lesen(&self, pfad: &Path, leser: &[Sid], max: usize) -> Result<Vec<u8>, Fehler> {
        let datei = winsys::verwaltet_oeffnen_leser(pfad, Art::Datei, leser)?;
        let mut bytes = Vec::new();
        let grenze = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
        datei
            .take(grenze)
            .read_to_end(&mut bytes)
            .map_err(|e| io_fehler(&e))?;
        Ok(bytes)
    }

    fn eigen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
        let griff = winsys::eigen_oeffnen(pfad, art, false)?;
        winsys::nicht_umgelenkt(pfad, &griff)
    }

    fn anlegen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
        winsys::eigen_anlegen(pfad, art).map(drop)
    }

    fn entfernen(&self, pfad: &Path) -> Result<(), Fehler> {
        std::fs::remove_file(pfad).map_err(|e| io_fehler(&e))
    }

    fn namen(&self, pfad: &Path) -> Result<Vec<String>, Fehler> {
        let mut namen = Vec::new();
        for e in std::fs::read_dir(pfad).map_err(|e| io_fehler(&e))? {
            let e = e.map_err(|e| io_fehler(&e))?;
            namen.push(e.file_name().into_string().map_err(|_| Fehler::Form)?);
        }
        Ok(namen)
    }
}

/// What the start hands to the server after step 3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bereit {
    /// The own SID (of `NT SERVICE\wb-halter`).
    pub eigen: Sid,
    /// `halter.json`.
    pub konfig: Konfig,
    /// The SIDs of the services to their role (section 2.2a, "Dienstnamen beim Start").
    pub rollen: BTreeMap<String, Rolle>,
}

/// The readers of the folder of the holder and of `halter.json`: the holder itself (`eigen`) and the service part of the model
/// route, `NT SERVICE\wb-modellweg`, whose SID is computed without the system (`winsys::dienst_sid`). The service part reads the
/// same file with the same two readers (contract modellweg, section 17a.10, point 3, step 2). alt: the holder as the one reader.
#[must_use]
pub fn leser(eigen: &Sid) -> [Sid; 2] {
    [eigen.clone(), winsys::dienst_sid(winsys::MODELLWEG_DIENST)]
}

/// Step 2: the level above, the folder and the file kept by the administrators with the readers of [`leser`], the form of
/// section 2.2a and the names of the services resolved. Every breach is [`Startfehler::Konfig`].
///
/// # Errors
/// [`Startfehler::Konfig`].
pub fn konfig_pruefen(
    sys: &impl System,
    orte: &Orte,
    eigen: &Sid,
) -> Result<(Konfig, BTreeMap<String, Rolle>), Startfehler> {
    sys.eltern(&orte.eltern).map_err(|_| Startfehler::Konfig)?;
    let leser = leser(eigen);
    sys.verwaltet_ordner(&orte.halter, &leser)
        .map_err(|_| Startfehler::Konfig)?;
    let bytes = sys
        .verwaltet_lesen(&orte.konfig(), &leser, konfig::GROESSE_MAX)
        .map_err(|_| Startfehler::Konfig)?;
    konfig::fuer_start_windows(&bytes, &eigen.text(), |name| {
        sys.konto_sid(name).ok().map(|s| s.text())
    })
    .map_err(|_| Startfehler::Konfig)
}

/// An own folder that the holder makes when it is missing: open it as own; a missing one is made with `winsys::eigen_anlegen` (an
/// entry made between is no error) and opened again. Every other error is `fehler`.
fn eigener_ordner(sys: &impl System, pfad: &Path, fehler: Startfehler) -> Result<(), Startfehler> {
    match sys.eigen(pfad, Art::Ordner) {
        Ok(()) => return Ok(()),
        Err(Fehler::Fehlt) => {}
        Err(_) => return Err(fehler),
    }
    match sys.anlegen(pfad, Art::Ordner) {
        Ok(()) | Err(Fehler::Besteht) => {}
        Err(_) => return Err(fehler),
    }
    sys.eigen(pfad, Art::Ordner).map_err(|_| fehler)
}

/// Whether `name` is a file of the chain, `halter*.jsonl`, without regard to case (NTFS does not tell case apart).
#[must_use]
pub fn kettendatei(name: &str) -> bool {
    // names on NTFS do not tell case apart: `HALTER.JSONL` is the same kind of file
    let klein = name.to_ascii_lowercase();
    klein.starts_with("halter")
        && klein
            .rsplit_once('.')
            .is_some_and(|(_, endung)| endung == "jsonl")
}

/// Step 3, the store: `geheim` is an own folder (made when missing). Every breach is [`Startfehler::AblageRechte`].
///
/// # Errors
/// [`Startfehler::AblageRechte`].
pub fn ablage_pruefen(sys: &impl System, orte: &Orte) -> Result<(), Startfehler> {
    eigener_ordner(sys, &orte.geheim(), Startfehler::AblageRechte)
}

/// Step 3, the chain (section 2.2a with the rule of 2.3 "Kette"): `protokoll` is an own folder (made when missing); a rest of the
/// probe file goes; the probe file is made exclusively as an own file and removed; every file `halter*.jsonl` is an own file.
/// Other files do not count. Every breach is [`Startfehler::KetteRechte`].
///
/// # Errors
/// [`Startfehler::KetteRechte`].
pub fn kette_pruefen(sys: &impl System, orte: &Orte) -> Result<(), Startfehler> {
    let f = Startfehler::KetteRechte;
    let ordner = orte.protokoll();
    eigener_ordner(sys, &ordner, f)?;
    let probe = ordner.join(PROBE);
    match sys.entfernen(&probe) {
        Ok(()) | Err(Fehler::Fehlt) => {}
        Err(_) => return Err(f),
    }
    sys.anlegen(&probe, Art::Datei).map_err(|_| f)?;
    sys.entfernen(&probe).map_err(|_| f)?;
    for name in sys.namen(&ordner).map_err(|_| f)? {
        if kettendatei(&name) {
            sys.eigen(&ordner.join(&name), Art::Datei).map_err(|_| f)?;
        }
    }
    Ok(())
}

/// Steps 2 and 3 in their order. The own SID is read first; failing that is [`Startfehler::Intern`].
///
/// # Errors
/// The [`Startfehler`] of the first failed step.
pub fn starten(sys: &impl System, orte: &Orte) -> Result<Bereit, Startfehler> {
    let eigen = sys.eigene_sid().map_err(|_| Startfehler::Intern)?;
    let (konfig, rollen) = konfig_pruefen(sys, orte, &eigen)?;
    ablage_pruefen(sys, orte)?;
    kette_pruefen(sys, orte)?;
    Ok(Bereit {
        eigen,
        konfig,
        rollen,
    })
}

/// The line of the start form (section 2.2a, "Startkonfiguration"), written once at every start in the start form: the code and
/// its fixed reason like every line of the holder, ASCII, without path, SID or content. Under Windows it goes to stderr and as a
/// warning to the event log, source `wb-halter` ([`crate::ereignis`]).
pub const UNKONFIGURIERT: &str = "halter.unkonfiguriert: Startkonfiguration, bedient niemanden";

/// What follows step 3 (section 2.2a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weiter {
    /// Step 4 and the server over the pipe.
    Pipe,
    /// The start form: no pipe, the line [`UNKONFIGURIERT`], then waiting for the stop.
    Startform,
}

/// The way after step 3: the start form of `halter.json` makes no pipe; every other valid file goes on to step 4.
#[must_use]
pub fn weiter(b: &Bereit) -> Weiter {
    if b.konfig.ist_startform() {
        Weiter::Startform
    } else {
        Weiter::Pipe
    }
}

/// The start form after step 3: writes [`UNKONFIGURIERT`] with LF to `journal` in one write (under Windows one write is one event,
/// section 2.2a, "Ereignisprotokoll"), then waits without a pipe until `halt` is set, looking every `takt`. The holder reads its file
/// only at the start; a new file counts after a restart of the service.
pub fn startform_halten(journal: &mut dyn Write, halt: &dyn Haltesignal, takt: Duration) {
    let _ = journal.write_all(format!("{UNKONFIGURIERT}\n").as_bytes());
    let _ = journal.flush();
    while !halt.gesetzt() {
        std::thread::sleep(takt);
    }
}

/// Step 4 without the system: the SIDs the list of the pipe allows, each without an app container (section 2.2): the persons of
/// `konten`, then the services of the roles. The two never share a SID (rule 5 of "Dienstnamen beim Start").
#[must_use]
pub fn erlaubte_sids(b: &Bereit) -> Vec<String> {
    b.konfig
        .konten
        .keys()
        .chain(b.rollen.keys())
        .cloned()
        .collect()
}

/// Step 4: the code of an error of `peerkanal` (`Server::anlegen`) to the error of the start. A taken name and a failed creation of
/// the first instance are [`Startfehler::PipeBelegt`] (exit 74, section 2.2); settings the library refuses (such as no allowed SID
/// or more than 64, OPEN of the build) are [`Startfehler::Intern`].
#[must_use]
pub fn pipe_fehler(code: &str) -> Startfehler {
    match code {
        "pk.name_belegt" | "pk.anlegen_fehlgeschlagen" => Startfehler::PipeBelegt,
        _ => Startfehler::Intern,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;

    const HALTER: &str = "S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801";
    const HUB: &str = "S-1-5-80-2503549882-1562915473-1525734050-821470894-2025607611";
    const PERSON: &str = "S-1-5-21-1000-1000-1000-1001";
    /// The SID of `NT SERVICE\wb-modellweg` (the rule of `RtlCreateServiceSid`; the same value in the tests of `winsys`).
    const MODELLWEG: &str = "S-1-5-80-3182365524-4227432959-46960747-2518925901-3894446873";
    /// The administrators and `SYSTEM`.
    const BA: &str = "S-1-5-32-544";
    const SY: &str = "S-1-5-18";
    /// Masks of the lists of section 2.2a: full access, the folder of the holder (`0x1200ad`), reading and traversing a folder
    /// (`0x1200a9`), reading a file (`FR`, `0x120089`), and changing a file without the list (`0x1301bf`).
    const FA: u32 = 0x001f_01ff;
    const ORDNER_HALTER: u32 = 0x0012_00ad;
    const ORDNER_LESEN: u32 = 0x0012_00a9;
    const FR: u32 = 0x0012_0089;
    const AENDERN: u32 = 0x0013_01bf;
    const KONFIG: &str = r#"{"fassung":1,"konten":{"S-1-5-21-1000-1000-1000-1001":{"person":null}},"rollen":{"hub":"NT SERVICE\\wb-hub"},"ziele":{},"server":{},"kids":{}}"#;

    /// A stand-in of the system: a set of entries with a fixed answer for some paths, and the log of every call.
    #[derive(Default)]
    struct Attrappe {
        /// Own entries that exist.
        da: RefCell<BTreeSet<PathBuf>>,
        /// Paths whose check, creation or removal fails with this error.
        fehler: BTreeMap<PathBuf, Fehler>,
        /// The bytes of `halter.json`.
        konfig: Vec<u8>,
        /// Errors of the calls without a path.
        eigene_sid_fehlt: bool,
        /// Names of the folder of the chain.
        namen: Vec<String>,
        /// The log: call and path.
        log: RefCell<Vec<String>>,
        /// The allowing entries (SID, mask) of the folder of the holder and of `halter.json`, judged by [`urteil`]; `None` for
        /// the lists the setup makes ([`listen_neu`]).
        listen: Option<Listen>,
    }

    /// The allowing entries (SID, mask) of one list.
    type Eintraege = Vec<(&'static str, u32)>;
    /// The lists of the folder of the holder and of `halter.json`.
    type Listen = (Eintraege, Eintraege);

    /// The lists of `halter\` and `halter.json` that the setup makes: the holder and the service part of the model route.
    fn listen_neu() -> Listen {
        (
            vec![
                (BA, FA),
                (SY, FA),
                (HALTER, ORDNER_HALTER),
                (MODELLWEG, ORDNER_LESEN),
            ],
            vec![(BA, FA), (SY, FA), (HALTER, FR), (MODELLWEG, FR)],
        )
    }

    /// The former lists, with the holder as the one reader.
    fn listen_alt() -> Listen {
        (
            vec![(BA, FA), (SY, FA), (HALTER, ORDNER_HALTER)],
            vec![(BA, FA), (SY, FA), (HALTER, FR)],
        )
    }

    /// The rule of `winsys::verwaltet_oeffnen_leser` on the allowing entries of a protected list without inherited entries, in
    /// short (the rule itself and its cases stand in `winsys`, `liste.rs`): every entry names the administrators, `SYSTEM` or a
    /// reader, and no reader holds a right to write, delete or change list or owner (on a file also not `FILE_APPEND_DATA`, the bit
    /// of `FILE_ADD_SUBDIRECTORY` on a folder).
    fn urteil(eintraege: &[(&str, u32)], leser: &[Sid], art: Art) -> Result<(), Fehler> {
        let verboten = 0x5000_0000
            | 0x0300_0000
            | 0x000d_0000
            | 0x0152
            | if art == Art::Datei { 0x4 } else { 0 };
        let gut = eintraege.iter().all(|(sid, maske)| {
            [BA, SY].contains(sid)
                || (leser.iter().any(|l| l.text() == *sid) && maske & verboten == 0)
        });
        if gut { Ok(()) } else { Err(Fehler::Offen) }
    }

    impl Attrappe {
        fn neu() -> Self {
            Self {
                konfig: KONFIG.as_bytes().to_vec(),
                ..Self::default()
            }
        }

        fn mit(mut self, pfad: &Path, f: Fehler) -> Self {
            self.fehler.insert(pfad.to_path_buf(), f);
            self
        }

        fn eintrag(&self, was: &str, pfad: &Path) -> Result<(), Fehler> {
            self.log
                .borrow_mut()
                .push(format!("{was} {}", pfad.display()));
            match self.fehler.get(pfad) {
                Some(f) => Err(*f),
                None => Ok(()),
            }
        }
    }

    impl System for Attrappe {
        fn eigene_sid(&self) -> Result<Sid, Fehler> {
            if self.eigene_sid_fehlt {
                return Err(Fehler::Os(5));
            }
            Sid::aus_text(HALTER)
        }

        fn konto_sid(&self, name: &str) -> Result<Sid, Fehler> {
            match name {
                r"NT SERVICE\wb-hub" => Sid::aus_text(HUB),
                _ => Err(Fehler::Os(1332)),
            }
        }

        fn eltern(&self, pfad: &Path) -> Result<(), Fehler> {
            self.eintrag("eltern", pfad)
        }

        fn verwaltet_ordner(&self, pfad: &Path, leser: &[Sid]) -> Result<(), Fehler> {
            self.eintrag("verwaltet", pfad)?;
            urteil(
                &self.listen.clone().unwrap_or_else(listen_neu).0,
                leser,
                Art::Ordner,
            )
        }

        fn verwaltet_lesen(
            &self,
            pfad: &Path,
            leser: &[Sid],
            max: usize,
        ) -> Result<Vec<u8>, Fehler> {
            assert_eq!(max, konfig::GROESSE_MAX);
            self.eintrag("lesen", pfad)?;
            urteil(
                &self.listen.clone().unwrap_or_else(listen_neu).1,
                leser,
                Art::Datei,
            )?;
            Ok(self.konfig.clone())
        }

        fn eigen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
            self.eintrag(&format!("eigen {art:?}"), pfad)?;
            if self.da.borrow().contains(pfad) {
                Ok(())
            } else {
                Err(Fehler::Fehlt)
            }
        }

        fn anlegen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
            self.eintrag(&format!("anlegen {art:?}"), pfad)?;
            if self.da.borrow_mut().insert(pfad.to_path_buf()) {
                Ok(())
            } else {
                Err(Fehler::Besteht)
            }
        }

        fn entfernen(&self, pfad: &Path) -> Result<(), Fehler> {
            self.eintrag("entfernen", pfad)?;
            if self.da.borrow_mut().remove(pfad) {
                Ok(())
            } else {
                Err(Fehler::Fehlt)
            }
        }

        fn namen(&self, pfad: &Path) -> Result<Vec<String>, Fehler> {
            self.eintrag("namen", pfad)?;
            Ok(self.namen.clone())
        }
    }

    fn orte() -> Orte {
        Orte::unter(Path::new(r"C:\ProgramData"))
    }

    /// The places of section 2.2a below `%ProgramData%`.
    #[test]
    fn orte_unter_programdata() {
        let o = orte();
        let text = |p: PathBuf| p.to_string_lossy().replace('/', "\\");
        assert_eq!(text(o.eltern.clone()), r"C:\ProgramData\agent-workbench");
        assert_eq!(
            text(o.halter.clone()),
            r"C:\ProgramData\agent-workbench\halter"
        );
        assert_eq!(
            text(o.konfig()),
            r"C:\ProgramData\agent-workbench\halter\halter.json"
        );
        assert_eq!(
            text(o.geheim()),
            r"C:\ProgramData\agent-workbench\halter\geheim"
        );
        assert_eq!(
            text(o.protokoll()),
            r"C:\ProgramData\agent-workbench\halter\protokoll"
        );
        assert_eq!(
            text(o.modellwahl()),
            r"C:\ProgramData\agent-workbench\halter\modellwahl"
        );
        assert_eq!(
            (DIENSTKONTO, PIPE, INSTANZEN, PROBE),
            (
                r"NT SERVICE\wb-halter",
                "wb-halter",
                64,
                ".halter-schreibprobe"
            )
        );
    }

    /// A first start: every check in its order, the two own folders are made, the probe is made and removed, and no model list
    /// is made at the start.
    #[test]
    fn erster_start_in_der_reihenfolge() {
        let a = Attrappe::neu();
        let o = orte();
        let b = starten(&a, &o).expect("start");
        assert_eq!(b.eigen.text(), HALTER);
        assert_eq!(
            b.rollen.into_iter().collect::<Vec<_>>(),
            [(HUB.to_owned(), Rolle::Hub)]
        );
        let p = |x: PathBuf| x.display().to_string();
        let probe = o.protokoll().join(PROBE);
        assert_eq!(
            *a.log.borrow(),
            [
                format!("eltern {}", p(o.eltern.clone())),
                format!("verwaltet {}", p(o.halter.clone())),
                format!("lesen {}", p(o.konfig())),
                format!("eigen Ordner {}", p(o.geheim())),
                format!("anlegen Ordner {}", p(o.geheim())),
                format!("eigen Ordner {}", p(o.geheim())),
                format!("eigen Ordner {}", p(o.protokoll())),
                format!("anlegen Ordner {}", p(o.protokoll())),
                format!("eigen Ordner {}", p(o.protokoll())),
                format!("entfernen {}", p(probe.clone())),
                format!("anlegen Datei {}", p(probe.clone())),
                format!("entfernen {}", p(probe.clone())),
                format!("namen {}", p(o.protokoll())),
            ]
        );
        assert!(!a.da.borrow().contains(&probe), "the probe is removed");
        assert!(!a.da.borrow().contains(&o.modellwahl()));
    }

    /// A second start finds both folders and makes nothing; the files of the chain are checked as own files, other names not.
    #[test]
    fn zweiter_start_prueft_die_kettendateien() {
        let o = orte();
        let mut a = Attrappe::neu();
        a.namen = [
            "halter.jsonl",
            "halter-2026-12.jsonl",
            "notiz.txt",
            "halter.jsonl.alt",
            ".halter-schreibprobe",
        ]
        .map(str::to_owned)
        .to_vec();
        for x in [
            o.geheim(),
            o.protokoll(),
            o.protokoll().join("halter.jsonl"),
            o.protokoll().join("halter-2026-12.jsonl"),
        ] {
            a.da.borrow_mut().insert(x);
        }
        assert!(starten(&a, &o).is_ok());
        let log = a.log.borrow();
        assert!(!log.iter().any(|z| z.starts_with("anlegen Ordner")));
        let dateien: Vec<&String> = log
            .iter()
            .filter(|z| z.starts_with("eigen Datei"))
            .collect();
        assert_eq!(dateien.len(), 2, "{log:?}");
        drop(log);
        // a file of the chain that is not own stops the start
        let mut b = Attrappe::neu();
        b.namen = vec!["halter.jsonl".to_owned()];
        b.da.borrow_mut().extend([o.geheim(), o.protokoll()]);
        assert_eq!(starten(&b, &o).err(), Some(Startfehler::KetteRechte));
    }

    /// Each failure of step 2 is exit 78 `halter.konfig`, before anything of step 3 runs.
    #[test]
    fn schritt_2_gegenproben() {
        let o = orte();
        for pfad in [o.eltern.clone(), o.halter.clone(), o.konfig()] {
            for f in [
                Fehler::Fremd,
                Fehler::Offen,
                Fehler::Umgelenkt,
                Fehler::Fehlt,
            ] {
                let a = Attrappe::neu().mit(&pfad, f);
                assert_eq!(
                    starten(&a, &o).err(),
                    Some(Startfehler::Konfig),
                    "{pfad:?} {f:?}"
                );
                assert!(
                    !a.log.borrow().iter().any(|z| z.starts_with("eigen")),
                    "step 3 ran"
                );
            }
        }
        for konfig in [
            b"{}".to_vec(),
            KONFIG.replace("wb-hub", "wb-fehlt").into_bytes(),
            KONFIG.replace(PERSON, "1000").into_bytes(),
            vec![b' '; konfig::GROESSE_MAX + 1],
        ] {
            let mut a = Attrappe::neu();
            a.konfig = konfig;
            assert_eq!(starten(&a, &o).err(), Some(Startfehler::Konfig));
        }
        let mut a = Attrappe::neu();
        a.eigene_sid_fehlt = true;
        assert_eq!(starten(&a, &o).err(), Some(Startfehler::Intern));
        assert!(a.log.borrow().is_empty());
    }

    /// The readers of `halter\` and `halter.json` (contract modellweg, 17a.10, point 3, step 2): the holder and the service part of
    /// the model route, in this order; the SID of the service part is computed, as `winsys` computes it.
    #[test]
    fn leser_sind_der_halter_und_der_dienstteil() {
        let eigen = Sid::aus_text(HALTER).expect("sid");
        assert_eq!(
            leser(&eigen).map(|s| s.text()),
            [HALTER.to_owned(), MODELLWEG.to_owned()]
        );
        assert_eq!(winsys::MODELLWEG_DIENST, "wb-modellweg");
    }

    /// The lists of `halter\` and `halter.json` at step 2: the former list (the holder alone) and the new one (with the service part
    /// of the model route) pass; a third allowing entry, a right to write for the service part, and the new list judged with the
    /// holder as the one reader (the check before the service part was a reader) are refused with 78 `halter.konfig`.
    #[test]
    fn schritt_2_listen_mit_zwei_lesern() {
        let o = orte();
        let eigen = Sid::aus_text(HALTER).expect("sid");
        for (listen, art) in [(listen_neu(), "neu"), (listen_alt(), "alt")] {
            let mut a = Attrappe::neu();
            a.listen = Some(listen);
            assert!(starten(&a, &o).is_ok(), "{art}");
        }
        let mut falsch = Vec::new();
        // a third allowing entry, on the folder and on the file
        let (mut ordner, datei) = listen_neu();
        ordner.push((PERSON, ORDNER_LESEN));
        falsch.push(((ordner, datei), "dritter Leser am Ordner"));
        let (ordner, mut datei) = listen_neu();
        datei.push((HUB, FR));
        falsch.push(((ordner, datei), "dritter Leser an der Datei"));
        // the service part with a right to write: changing the file, full access, making folders in halter\
        for maske in [AENDERN, FA] {
            let (ordner, mut datei) = listen_neu();
            datei[3] = (MODELLWEG, maske);
            falsch.push(((ordner, datei), "Dienstteil schreibt die Datei"));
        }
        let (mut ordner, datei) = listen_neu();
        ordner[3] = (MODELLWEG, ORDNER_HALTER | 0x2);
        falsch.push(((ordner, datei), "Dienstteil schreibt in den Ordner"));
        for (listen, art) in falsch {
            let mut a = Attrappe::neu();
            a.listen = Some(listen);
            assert_eq!(starten(&a, &o).err(), Some(Startfehler::Konfig), "{art}");
            assert!(
                !a.log.borrow().iter().any(|z| z.starts_with("eigen")),
                "step 3 ran: {art}"
            );
        }
        // the counter-check: with the holder as the one reader (the check before this change) the new list is refused, the
        // former one passes
        let (ordner, datei) = listen_neu();
        assert_eq!(
            urteil(&ordner, std::slice::from_ref(&eigen), Art::Ordner),
            Err(Fehler::Offen)
        );
        assert_eq!(
            urteil(&datei, std::slice::from_ref(&eigen), Art::Datei),
            Err(Fehler::Offen)
        );
        let (ordner, datei) = listen_alt();
        assert_eq!(
            urteil(&ordner, std::slice::from_ref(&eigen), Art::Ordner),
            Ok(())
        );
        assert_eq!(
            urteil(&datei, std::slice::from_ref(&eigen), Art::Datei),
            Ok(())
        );
    }

    /// Each failure at the store is exit 78 `halter.ablage_rechte`, before the chain.
    #[test]
    fn schritt_3_ablage_gegenproben() {
        let o = orte();
        let g = o.geheim();
        for f in [
            Fehler::Fremd,
            Fehler::Offen,
            Fehler::Umgelenkt,
            Fehler::Art,
            Fehler::Os(5),
        ] {
            let a = Attrappe::neu().mit(&g, f);
            assert_eq!(
                starten(&a, &o).err(),
                Some(Startfehler::AblageRechte),
                "{f:?}"
            );
            assert!(!a.log.borrow().iter().any(|z| z.contains("protokoll")));
        }
    }

    /// Each failure at the chain is exit 78 `halter.kette_rechte`: the folder, the rest of the probe, the probe made or removed, the
    /// listing.
    #[test]
    fn schritt_3_kette_gegenproben() {
        let o = orte();
        let probe = o.protokoll().join(PROBE);
        for (pfad, f) in [
            (o.protokoll(), Fehler::Fremd),
            (o.protokoll(), Fehler::Offen),
            (o.protokoll(), Fehler::Umgelenkt),
            (probe.clone(), Fehler::Os(5)),
            (probe.clone(), Fehler::Besteht),
        ] {
            let a = Attrappe::neu().mit(&pfad, f);
            assert_eq!(
                starten(&a, &o).err(),
                Some(Startfehler::KetteRechte),
                "{pfad:?} {f:?}"
            );
        }
        // the rest of an earlier probe goes first, then the probe is made anew
        let a = Attrappe::neu();
        a.da.borrow_mut().insert(probe.clone());
        assert!(starten(&a, &o).is_ok());
        assert!(!a.da.borrow().contains(&probe));
    }

    /// A folder made by another between the check and the creation counts once it is own.
    #[test]
    fn ordner_zwischendurch_angelegt() {
        struct Zwischen(Attrappe);
        impl System for Zwischen {
            fn eigene_sid(&self) -> Result<Sid, Fehler> {
                self.0.eigene_sid()
            }
            fn konto_sid(&self, n: &str) -> Result<Sid, Fehler> {
                self.0.konto_sid(n)
            }
            fn eltern(&self, p: &Path) -> Result<(), Fehler> {
                self.0.eltern(p)
            }
            fn verwaltet_ordner(&self, p: &Path, l: &[Sid]) -> Result<(), Fehler> {
                self.0.verwaltet_ordner(p, l)
            }
            fn verwaltet_lesen(&self, p: &Path, l: &[Sid], m: usize) -> Result<Vec<u8>, Fehler> {
                self.0.verwaltet_lesen(p, l, m)
            }
            fn eigen(&self, p: &Path, a: Art) -> Result<(), Fehler> {
                self.0.eigen(p, a)
            }
            fn anlegen(&self, p: &Path, a: Art) -> Result<(), Fehler> {
                if a == Art::Ordner {
                    self.0.da.borrow_mut().insert(p.to_path_buf());
                    return Err(Fehler::Besteht);
                }
                self.0.anlegen(p, a)
            }
            fn entfernen(&self, p: &Path) -> Result<(), Fehler> {
                self.0.entfernen(p)
            }
            fn namen(&self, p: &Path) -> Result<Vec<String>, Fehler> {
                self.0.namen(p)
            }
        }
        assert!(starten(&Zwischen(Attrappe::neu()), &orte()).is_ok());
    }

    #[test]
    fn name_der_kettendateien() {
        for gut in [
            "halter.jsonl",
            "halter-2026-12.jsonl",
            "halterx.jsonl",
            "HALTER.JSONL",
            "Halter.Jsonl",
        ] {
            assert!(kettendatei(gut), "{gut}");
        }
        for schlecht in [
            "halter.json",
            "halter.jsonlx",
            "x-halter.jsonl",
            "halter.jsonl.alt",
            ".halter-schreibprobe",
            "jsonl",
            "halter",
        ] {
            assert!(!kettendatei(schlecht), "{schlecht}");
        }
    }

    /// Step 4 without the system: persons and services in the list of the pipe; the codes of `peerkanal` to the exit codes.
    #[test]
    fn schritt_4_ohne_system() {
        let b = starten(&Attrappe::neu(), &orte()).expect("start");
        assert_eq!(erlaubte_sids(&b), [PERSON.to_owned(), HUB.to_owned()]);
        assert_eq!(pipe_fehler("pk.name_belegt"), Startfehler::PipeBelegt);
        assert_eq!(
            pipe_fehler("pk.anlegen_fehlgeschlagen"),
            Startfehler::PipeBelegt
        );
        assert_eq!(pipe_fehler("pk.vorgabe_ungueltig"), Startfehler::Intern);
        assert_eq!(pipe_fehler("pk.io"), Startfehler::Intern);
        assert_eq!(Startfehler::PipeBelegt.teile().0, 74);
    }

    const STARTFORM: &str =
        r#"{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}"#;

    /// The start form passes steps 2 and 3 in the same order as every file and goes to no pipe; any other valid file goes to the
    /// pipe.
    #[test]
    fn startform_ohne_pipe() {
        let o = orte();
        let mut leer = Attrappe::neu();
        leer.konfig = STARTFORM.as_bytes().to_vec();
        let bereit = starten(&leer, &o).expect("start form");
        assert_eq!(weiter(&bereit), Weiter::Startform);
        assert!(erlaubte_sids(&bereit).is_empty() && bereit.rollen.is_empty());
        let normal = Attrappe::neu();
        let bereit_normal = starten(&normal, &o).expect("start");
        assert_eq!(weiter(&bereit_normal), Weiter::Pipe);
        assert_eq!(
            *leer.log.borrow(),
            *normal.log.borrow(),
            "steps 2 and 3 alike"
        );
        // the start form with a role is no start form: step 2 refuses it
        let mut mit_rolle = Attrappe::neu();
        mit_rolle.konfig = STARTFORM
            .replacen(
                r#""rollen":{}"#,
                r#""rollen":{"hub":"NT SERVICE\\wb-hub"}"#,
                1,
            )
            .into_bytes();
        assert_eq!(starten(&mit_rolle, &o).err(), Some(Startfehler::Konfig));
    }

    /// The line of the start form: once, ASCII, at most 200 bytes, a row of the contract; then the wait lasts until the stop.
    #[test]
    fn startform_zeile_und_warten() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Instant;
        assert!(UNKONFIGURIERT.is_ascii() && UNKONFIGURIERT.len() <= 200);
        assert!(UNKONFIGURIERT.starts_with("halter.unkonfiguriert: "));
        let vertrag = include_str!("../../../spec/halter/README.md");
        assert!(
            vertrag.contains(&format!("`{UNKONFIGURIERT}`")),
            "the line is no text of the contract"
        );
        let halt = Arc::new(AtomicBool::new(false));
        let h = Arc::clone(&halt);
        // measured before the setter starts: its 80 ms count from its own start, so the wait cannot end before this point plus 80 ms
        let beginn = Instant::now();
        let setzer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            h.store(true, Ordering::Relaxed);
        });
        let journal = halten_mit_frist(Vec::new(), Arc::clone(&halt), Duration::from_millis(5));
        assert!(
            beginn.elapsed() >= Duration::from_millis(80),
            "waits for the stop"
        );
        setzer.join().expect("thread");
        assert_eq!(journal, format!("{UNKONFIGURIERT}\n").into_bytes());
        // a stop set before: the line, then the end at once
        let beginn = Instant::now();
        let j = halten_mit_frist(
            Vec::new(),
            Arc::new(AtomicBool::new(true)),
            Duration::from_secs(30),
        );
        assert!(beginn.elapsed() < Duration::from_secs(5));
        assert_eq!(j, journal);
        // the line comes in one write: under Windows one write of the journal is one event
        let w = halten_mit_frist(
            Schreibzaehler::default(),
            Arc::new(AtomicBool::new(true)),
            Duration::from_secs(30),
        );
        assert_eq!(w.stuecke, vec![journal.clone()]);
    }

    /// `startform_halten` in a thread of its own: a wait that never ends (a stop signal that is never seen) fails the test after
    /// 10 s instead of holding it until the outer limit. Gives the writer back.
    fn halten_mit_frist<W: Write + Send + 'static>(
        mut journal: W,
        halt: std::sync::Arc<std::sync::atomic::AtomicBool>,
        takt: Duration,
    ) -> W {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            startform_halten(&mut journal, &*halt, takt);
            let _ = tx.send(journal);
        });
        rx.recv_timeout(Duration::from_secs(10))
            .expect("the wait did not end within 10 s after the stop")
    }

    /// A writer that keeps each write as one piece.
    #[derive(Default)]
    struct Schreibzaehler {
        stuecke: Vec<Vec<u8>>,
    }

    impl Write for Schreibzaehler {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.stuecke.push(b.to_vec());
            Ok(b.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Outside Windows the real system refuses every call; the start ends at the own SID (fail closed).
    #[cfg(not(windows))]
    #[test]
    fn echt_ausserhalb_von_windows() {
        assert_eq!(starten(&Echt, &orte()).err(), Some(Startfehler::Intern));
        let o = orte();
        let sid = Sid::system();
        assert_eq!(
            konfig_pruefen(&Echt, &o, &sid).err(),
            Some(Startfehler::Konfig)
        );
        assert_eq!(
            ablage_pruefen(&Echt, &o).err(),
            Some(Startfehler::AblageRechte)
        );
        assert_eq!(
            kette_pruefen(&Echt, &o).err(),
            Some(Startfehler::KetteRechte)
        );
    }

    /// Outside Windows the real system refuses each call that goes to `winsys` with `System` (fail closed): the check of the
    /// folder above, the checks of the folders and files of the service, and the making of an own entry. The path has the form of
    /// Windows, so the refusal comes from the system and not from the form.
    #[cfg(not(windows))]
    #[test]
    fn echt_verweigert_jeden_aufruf_von_winsys() {
        let p = Path::new(r"C:\ProgramData\agent-workbench\halter");
        let sid = Sid::system();
        assert_eq!(System::eltern(&Echt, p), Err(Fehler::System));
        assert_eq!(
            System::verwaltet_ordner(&Echt, p, std::slice::from_ref(&sid)),
            Err(Fehler::System)
        );
        assert_eq!(
            System::verwaltet_lesen(&Echt, p, std::slice::from_ref(&sid), 10),
            Err(Fehler::System)
        );
        assert_eq!(System::eigen(&Echt, p, Art::Ordner), Err(Fehler::System));
        assert_eq!(System::anlegen(&Echt, p, Art::Datei), Err(Fehler::System));
    }

    /// The real system: the calls of `std::fs` against a folder of the test (any system); a missing entry is `Fehlt`.
    #[test]
    fn echt_std_fs_aufrufe() {
        let h = std::env::temp_dir().join(format!("halter-start-windows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).expect("folder of the test");
        let datei = h.join("halter-2026-12.jsonl");
        std::fs::write(&datei, b"{}\n").expect("file");
        std::fs::create_dir(h.join("ordner")).expect("folder");
        assert_eq!(
            System::namen(&Echt, &h).map(|mut n| {
                n.sort();
                n
            }),
            Ok(vec!["halter-2026-12.jsonl".to_owned(), "ordner".to_owned()])
        );
        assert_eq!(System::namen(&Echt, &h.join("fehlt")), Err(Fehler::Fehlt));
        assert_eq!(System::entfernen(&Echt, &datei), Ok(()));
        assert!(!datei.exists());
        assert_eq!(System::entfernen(&Echt, &datei), Err(Fehler::Fehlt));
        let _ = std::fs::remove_dir_all(h);
    }

    /// The mapping of an error of `std::io` to the error of the layer: a missing entry is `Fehlt`, any other error carries its
    /// number, and `-1` where it has none.
    #[test]
    fn io_fehler_nach_art() {
        use std::io::{Error, ErrorKind};
        assert_eq!(io_fehler(&Error::from(ErrorKind::NotFound)), Fehler::Fehlt);
        assert_eq!(io_fehler(&Error::from_raw_os_error(5)), Fehler::Os(5));
        assert_eq!(io_fehler(&Error::other("ohne Nummer")), Fehler::Os(-1));
    }
}

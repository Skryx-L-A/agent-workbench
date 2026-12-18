//! The point under Windows (contract 6, section 16): the frame of the service, start steps 0 to 14 of 16.8, the calls of `winsys`
//! behind the trait of the start, the store of contract 9 over own files (16.5), the pipes of 16.3 and the loop under the stop.
//!
//! The order of the start, every code and the forms of the pipes are tested on every system in `crate::huelle::windows::start`;
//! this module only joins them to the system, without `unsafe`: every call goes through `winsys` (the security descriptor at an
//! open handle for the rule `kette_datei` through `winsys::beschreibung_von`), `peerkanal`, `dienstrahmen` and `getrandom`.
//!
//! SECURITY: every entry is checked at its open handle before a byte is read; any doubt ends the start (fail closed). A refusal of
//! `peerkanal` is written to stderr, the event log and the chain; a panic ends the process with 70.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use dienstrahmen::Startfehler;
use dienstrahmen::ereignis::Ereignistyp;
use dienstrahmen::sys::{FreierDienst, Lauf, protokoll_ereignis_von};
use peerkanal::{Annahme, Server};
use winsys::{Art, Fehler, Sid};

use crate::huelle::speicher::{Ablage, SpeicherAuf, Zufall, fehler};
use crate::huelle::windows::start::{self, Abbruch, Geladen, INSTANZEN, Orte, System};
use crate::huelle::windows::{DIENST, KonfigWindows};
use crate::huelle::{
    Nachricht, RAHMEN_FRIST, Stelle, abweisung_zeile, jetzt_ms, pflegen_beim_start, schleife_bis,
    verbindung_bedienen_mit,
};
use crate::{Aufrufer, Personenspeicher};

/// The source of the event log (16.8, "Ereignisprotokoll"): the name of the service.
const QUELLE: &str = DIENST;
/// The event of an end of the start, of a warning, a refusal and a frame error.
const ID: u32 = 1;
/// The event of a panic.
const ID_PANIK: u32 = 2;
/// The line of a panic in a thread of the accept or in the loop.
const PANIK_ZEILE: &str = "werkbank-stelle: panik: Panik in einem Faden, Ende mit 70";
/// The line of the start form (16.4, "Startform").
const UNKONFIGURIERT: &str =
    "werkbank-stelle: stelle.unkonfiguriert: Startkonfiguration, bedient niemanden";
/// The wait between two tries of the accept after an error of the system.
const NACH_FEHLER: Duration = Duration::from_millis(100);

/// One line of the operating log: stderr and the event `ID` of the type `typ`. A failed write of the event changes nothing.
fn melden(typ: Ereignistyp, zeile: &str) {
    #[allow(
        clippy::print_stderr,
        reason = "the operating log of the point is stderr (section 13.3)"
    )]
    {
        eprintln!("{zeile}");
    }
    let _ = protokoll_ereignis_von(QUELLE, typ, ID, zeile);
}

/// Runs `f`; a panic writes the event ID 2 and ends the process with 70 without `SERVICE_STOPPED` (16.8, "Panik").
fn bewacht(f: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(f)).is_err() {
        #[allow(
            clippy::print_stderr,
            reason = "the operating log of the point is stderr (section 13.3)"
        )]
        {
            eprintln!("{PANIK_ZEILE}");
        }
        let _ = protokoll_ereignis_von(QUELLE, Ereignistyp::Fehler, ID_PANIK, PANIK_ZEILE);
        std::process::exit(i32::from(dienstrahmen::PANIK));
    }
}

fn io_fehler(e: &std::io::Error) -> Fehler {
    if e.kind() == std::io::ErrorKind::NotFound {
        Fehler::Fehlt
    } else {
        Fehler::Os(e.raw_os_error().unwrap_or(-1))
    }
}

/// At most `max` + 1 bytes of `datei`.
fn hoechstens_lesen(datei: File, max: usize) -> Result<Vec<u8>, Fehler> {
    let mut bytes = Vec::new();
    let grenze = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1);
    datei
        .take(grenze)
        .read_to_end(&mut bytes)
        .map_err(|e| io_fehler(&e))?;
    Ok(bytes)
}

/// The text of the entry `name` in the folder `ordner`, with `\` as in the configuration.
fn unter(ordner: &Path, name: &str) -> PathBuf {
    PathBuf::from(format!("{}\\{name}", ordner.to_string_lossy()))
}

/// `READ_CONTROL`.
const READ_CONTROL: u32 = 0x0002_0000;
/// `FILE_READ_ATTRIBUTES`.
const FILE_READ_ATTRIBUTES: u32 = 0x80;
/// `SYNCHRONIZE`.
const SYNCHRONIZE: u32 = 0x0010_0000;
/// `FILE_SHARE_READ | FILE_SHARE_WRITE`.
const TEILEN: u32 = 0x1 | 0x2;
/// `FILE_FLAG_OPEN_REPARSE_POINT`: the entry itself, never the target of a link.
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
/// `FILE_ATTRIBUTE_REPARSE_POINT`.
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// The calls of the system for the start (`crate::huelle::windows::start::System`).
struct Echt;

impl System for Echt {
    fn eigene_sid(&self) -> Result<Sid, Fehler> {
        winsys::eigene_sid()
    }

    fn eltern(&self, pfad: &Path) -> Result<(), Fehler> {
        winsys::eltern_oeffnen(pfad).map(drop)
    }

    fn verwaltet_ordner(&self, pfad: &Path, leser: &Sid) -> Result<(), Fehler> {
        winsys::verwaltet_oeffnen(pfad, Art::Ordner, leser).map(drop)
    }

    fn verwaltet_lesen(&self, pfad: &Path, leser: &Sid, max: usize) -> Result<Vec<u8>, Fehler> {
        hoechstens_lesen(winsys::verwaltet_oeffnen(pfad, Art::Datei, leser)?, max)
    }

    fn eigen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
        let griff = winsys::eigen_oeffnen(pfad, art, false)?;
        winsys::nicht_umgelenkt(pfad, &griff)
    }

    fn anlegen(&self, pfad: &Path, art: Art) -> Result<(), Fehler> {
        winsys::eigen_anlegen(pfad, art).map(drop)
    }

    fn eigen_lesen(&self, pfad: &Path, max: usize) -> Result<Vec<u8>, Fehler> {
        let griff = winsys::eigen_oeffnen(pfad, Art::Datei, true)?;
        winsys::nicht_umgelenkt(pfad, &griff)?;
        hoechstens_lesen(griff, max)
    }

    fn eigen_schreiben(&self, pfad: &Path, bytes: &[u8]) -> Result<(), Fehler> {
        let mut griff = winsys::eigen_anlegen(pfad, Art::Datei)?;
        griff.write_all(bytes).map_err(|e| io_fehler(&e))?;
        griff.sync_all().map_err(|e| io_fehler(&e))
    }

    fn zufall(&self) -> Zufall {
        Box::new(|| {
            let mut b = [0_u8; 32];
            getrandom::fill(&mut b).ok()?;
            Some(b)
        })
    }

    fn speicher(
        &self,
        ordner: &Path,
        zufall: Zufall,
        jetzt_ms: i64,
    ) -> Result<Arc<dyn Personenspeicher>, &'static str> {
        let ablage = Eigene::oeffnen(ordner)?;
        let s = SpeicherAuf::oeffnen(ablage, zufall, jetzt_ms)?;
        Ok(Arc::new(s))
    }

    fn namen(&self, pfad: &Path) -> Result<Vec<String>, Fehler> {
        let mut namen = Vec::new();
        for e in std::fs::read_dir(pfad).map_err(|e| io_fehler(&e))? {
            let e = e.map_err(|e| io_fehler(&e))?;
            namen.push(e.file_name().into_string().map_err(|_| Fehler::Form)?);
        }
        Ok(namen)
    }

    fn kette_datei(&self, pfad: &Path, eigen: &Sid) -> Result<(), Fehler> {
        let griff = OpenOptions::new()
            .access_mode(READ_CONTROL | FILE_READ_ATTRIBUTES | SYNCHRONIZE)
            .share_mode(TEILEN)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(pfad)
            .map_err(|e| io_fehler(&e))?;
        let daten = griff.metadata().map_err(|e| io_fehler(&e))?;
        if daten.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Fehler::Umgelenkt);
        }
        if !daten.is_file() {
            return Err(Fehler::Art);
        }
        winsys::nicht_umgelenkt(pfad, &griff)?;
        winsys::regel::kette_datei(&winsys::beschreibung_von(&griff)?, eigen)
    }
}

/// The folder of the store of contract 9 (16.5, `personenbezug`): every file an own file, checked at its handle; a new file is
/// made own with `winsys::eigen_anlegen`, written, flushed and renamed over the old one.
struct Eigene {
    ordner: PathBuf,
}

impl Eigene {
    /// The own folder `ordner`, checked at its handle, not redirected, and outside of every repository.
    fn oeffnen(ordner: &Path) -> Result<Self, &'static str> {
        let griff =
            winsys::eigen_oeffnen(ordner, Art::Ordner, false).map_err(|_| fehler::UNSICHER)?;
        winsys::nicht_umgelenkt(ordner, &griff).map_err(|_| fehler::UNSICHER)?;
        let echt = winsys::kanonisch(&griff).map_err(|_| fehler::UNSICHER)?;
        ausserhalb_eines_repos(Path::new(&echt))?;
        Ok(Self {
            ordner: ordner.to_path_buf(),
        })
    }

    /// An own file of the folder, open for reading and checked at its handle.
    fn datei(&self, name: &str) -> Result<File, Fehler> {
        let pfad = unter(&self.ordner, name);
        let griff = winsys::eigen_oeffnen(&pfad, Art::Datei, true)?;
        winsys::nicht_umgelenkt(&pfad, &griff)?;
        Ok(griff)
    }
}

/// The folder and every folder above it, on the resolved path, hold no entry `.git` (as under Unix).
fn ausserhalb_eines_repos(ordner: &Path) -> Result<(), &'static str> {
    for stufe in ordner.ancestors() {
        match std::fs::symlink_metadata(stufe.join(".git")) {
            Ok(_) => return Err(fehler::IM_REPO),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(fehler::IO),
        }
    }
    Ok(())
}

impl Ablage for Eigene {
    type Sperre = File;

    fn lesen(&self, name: &str, max: usize) -> Result<Option<Vec<u8>>, &'static str> {
        match self.datei(name) {
            Ok(griff) => hoechstens_lesen(griff, max)
                .map(Some)
                .map_err(|_| fehler::IO),
            Err(Fehler::Fehlt) => Ok(None),
            Err(_) => Err(fehler::UNSICHER),
        }
    }

    fn ersetzen(&self, name: &str, neu: &str, bytes: &[u8]) -> Result<(), &'static str> {
        let neu = unter(&self.ordner, neu);
        let geschrieben = winsys::eigen_anlegen(&neu, Art::Datei)
            .map_err(|_| fehler::IO)
            .and_then(|mut griff| {
                griff
                    .write_all(bytes)
                    .and_then(|()| griff.sync_all())
                    .map_err(|_| fehler::IO)
            })
            .and_then(|()| {
                std::fs::rename(&neu, unter(&self.ordner, name)).map_err(|_| fehler::IO)
            });
        if geschrieben.is_err() {
            let _ = std::fs::remove_file(&neu);
        }
        geschrieben
    }

    fn sperre_anlegen(&self) -> Result<(), &'static str> {
        // The handle of the making is closed before the check. It holds DELETE and shares no delete, so while it lives the open of
        // the check fails with a sharing violation; a store made in this run would end with `speicher_unsicher`.
        let angelegt =
            winsys::eigen_anlegen(&unter(&self.ordner, "zuordnung.sperre"), Art::Datei).map(drop);
        match angelegt {
            Ok(()) | Err(Fehler::Besteht) => self
                .datei("zuordnung.sperre")
                .map(drop)
                .map_err(|_| fehler::UNSICHER),
            Err(_) => Err(fehler::UNSICHER),
        }
    }

    fn sperren(&self) -> Result<File, &'static str> {
        let griff = self
            .datei("zuordnung.sperre")
            .map_err(|_| fehler::UNSICHER)?;
        griff.lock().map_err(|_| fehler::IO)?;
        Ok(griff)
    }
}

/// Accepts the clients of one pipe until the stop: each confirmed connection is served in a thread of its own with the read limit
/// of a frame. A refusal is written by the hook of the pipe, not here.
fn annehmen(server: &Server, aufrufer: Aufrufer, tx: &mpsc::Sender<Nachricht>, halt: &AtomicBool) {
    while !halt.load(Ordering::SeqCst) {
        let Ok(annahme) = server.annehmen() else {
            std::thread::sleep(NACH_FEHLER);
            continue;
        };
        // after the stop no new connection (16.8, "Stopp und Herunterfahren")
        let Annahme::Vorlaeufig(v) = annahme else {
            continue;
        };
        if halt.load(Ordering::SeqCst) {
            break;
        }
        let Ok(mut verbindung) = v.bestaetigen() else {
            continue;
        };
        verbindung.lesefrist(Some(RAHMEN_FRIST));
        let tx = tx.clone();
        std::thread::spawn(move || {
            bewacht(|| {
                verbindung_bedienen_mit(verbindung, aufrufer, &tx, &|z| {
                    melden(Ereignistyp::Warnung, z);
                });
            });
        });
    }
}

/// Step 13: the pipes of the configuration (16.3), each with the hook that reports a refusal to stderr, to the event log and as
/// a message to the loop (`kanal.abgewiesen`).
fn pipes(
    konfig: &KonfigWindows,
    tx: &mpsc::Sender<Nachricht>,
) -> Result<Vec<(Aufrufer, Server)>, Abbruch> {
    let mut aus = Vec::new();
    for (art, _, vorgabe) in start::vorgaben(konfig).map_err(|c| (74, c))? {
        let mut server = Server::anlegen(vorgabe).map_err(|f| (74, f.code.als_str()))?;
        let tx = tx.clone();
        server.bei_abweisung(move |e| {
            let grund = e.grund.als_text();
            melden(
                Ereignistyp::Warnung,
                &abweisung_zeile(e.kanal.als_str(), e.code().als_str(), &grund),
            );
            let _ = tx.send(Nachricht::Abweisung(grund));
        });
        aus.push((art, server));
    }
    Ok(aus)
}

/// Step 3 of 16.8 as a decision: the result of `winsys::kernabbild_abschirmen` is the start, or the end with 5 and the fixed code of
/// the reason (`kernabbild.wer_ausschluss`, `kernabbild.localdumps_fehlt`, `_typ`, `_wert`). Apart from the call so that a test can
/// feed it every reason without the registry.
fn kernabbild_schritt(abschirmung: Result<(), winsys::Kernabbildfehler>) -> Result<(), Abbruch> {
    abschirmung.map_err(|f| (5, f.code()))
}

/// Steps 3 to 14 of 16.8; returns at the stop, or with the end of the start.
fn dienen(lauf: &Lauf) -> Result<(), Abbruch> {
    // step 3: the core image, before any read
    kernabbild_schritt(winsys::kernabbild_abschirmen())?;
    // %ProgramData% as the system names it, never from the environment
    let programmdaten = winsys::programmdaten().map_err(|_| (78, "konfig_unsicher"))?;
    let orte = Orte::unter(&programmdaten.to_string_lossy());
    // The restore folder (contract sicherung, section 20): before the first read of the data and before the first line.
    rueckspiel_schritt(&programmdaten, &orte)?;
    // steps 4 to 11
    let Geladen { konfig, zustand } = start::starten(&Echt, &orte, jetzt_ms())?;
    // the pruning of the chain before its check (contract 5, section 5.8), with the retention of the company default
    let tage = start::aufbewahrung_aus(vorgabe_leser::pruefen_oder_fehlt(
        &orte.firmenvorgabe().to_string_lossy(),
        vorgabe_leser::Eigner::helfer(),
    ));
    let heute = pflegen_beim_start(&konfig.protokoll, tage, jetzt_ms());
    // step 11, the chain itself (`pruefe_quelle`)
    let stelle = Mutex::new(
        Stelle::neu(zustand, &konfig.protokoll)
            .map_err(|c| (78, c))?
            .mit_aufbewahrung(tage, heute),
    );
    let halt = lauf.halt();
    // step 12: the start form serves nobody and waits for the stop
    if konfig.startform() {
        lauf.laeuft();
        melden(Ereignistyp::Warnung, UNKONFIGURIERT);
        while !halt.gestoppt(u32::MAX) {}
        return Ok(());
    }
    // step 13
    let (tx, rx) = mpsc::channel();
    let server = pipes(&konfig, &tx)?;
    // step 14
    let gestoppt = Arc::new(AtomicBool::new(false));
    for (art, s) in server {
        let s = Arc::new(s);
        for _ in 0..INSTANZEN {
            let (s, tx, gestoppt) = (Arc::clone(&s), tx.clone(), Arc::clone(&gestoppt));
            std::thread::spawn(move || bewacht(|| annehmen(&s, art, &tx, &gestoppt)));
        }
    }
    drop(tx);
    let wache = Arc::clone(&gestoppt);
    std::thread::spawn(move || {
        while !halt.gestoppt(u32::MAX) {}
        wache.store(true, Ordering::SeqCst);
    });
    lauf.laeuft();
    bewacht(|| schleife_bis(&stelle, &gestoppt, &rx));
    if gestoppt.load(Ordering::SeqCst) {
        // the running event has ended under the lock; no later one begins
        drop(stelle.lock());
        Ok(())
    } else {
        Err((70, "schleife_beendet"))
    }
}

/// The service side of the restore folder (contract sicherung, section 20.2) through `winsys` only.
struct Rueckspiel {
    eigen: Sid,
}

impl sicherung::rueckspiel::Dienst for Rueckspiel {
    // Step 2: folder, `manifest.json` and every file carry the class `verwaltet` with the own SID as the one reader.
    fn liste_ok(&self, pfad: &Path) -> bool {
        let art = if pfad.is_dir() {
            Art::Ordner
        } else {
            Art::Datei
        };
        winsys::verwaltet_oeffnen(pfad, art, &self.eigen).is_ok()
    }

    // Step 5: each file new in the own class (`winsys::eigen_anlegen`), written and flushed.
    fn anlegen(&self, pfad: &Path, bytes: &[u8]) -> Result<(), ()> {
        let mut griff = winsys::eigen_anlegen(pfad, Art::Datei).map_err(drop)?;
        griff.write_all(bytes).map_err(drop)?;
        griff.sync_all().map_err(drop)
    }

    // Step 6: the reconciliation with the deletion marks runs right after, in `start::starten` (the store reconciles at
    // `oeffnen`, contract personenbezug, section 6); the marks of a chain in the quarantine are already applied by stage 8 of
    // the restore, which wrote `zuordnung.json` into this folder.
    fn abgleich(&self) -> Result<(), ()> {
        Ok(())
    }
}

/// Takes over `%ProgramData%\agent-workbench\rueckspiel\stelle\` when it holds a finished restore. A refusal stops the start
/// (exit 78) with an event; the folder stays for the IT.
fn rueckspiel_schritt(programmdaten: &Path, orte: &Orte) -> Result<(), Abbruch> {
    let ordner = programmdaten
        .join("agent-workbench")
        .join("rueckspiel")
        .join("stelle");
    if std::fs::symlink_metadata(ordner.join("manifest.json")).is_err() {
        return Ok(());
    }
    let eigen = winsys::eigene_sid().map_err(|_| (78, "rueckspiel.liste"))?;
    match sicherung::rueckspiel::uebernehmen(&ordner, "stelle", &orte.stelle, &Rueckspiel { eigen })
    {
        Ok(dateien) => {
            if !dateien.is_empty() {
                melden(Ereignistyp::Warnung, "rueckspiel.uebernommen");
            }
            Ok(())
        }
        Err(c) => {
            melden(Ereignistyp::Fehler, c.name());
            Err((78, c.name()))
        }
    }
}

/// The point as a service of the frame without a pipe of the frame: its pipes come from `peerkanal` (step 13).
struct Dienst;

static STELLE: Dienst = Dienst;

impl FreierDienst for Dienst {
    const NAME: &'static str = DIENST;

    fn laufen(&self, lauf: &Lauf) -> Result<(), Startfehler> {
        dienen(lauf).map_err(|(code, grund)| {
            // the line goes to stderr through the frame, the event (type error) from here
            let zeile = format!("werkbank-stelle: {grund}");
            let _ = protokoll_ereignis_von(QUELLE, Ereignistyp::Fehler, ID, &zeile);
            Startfehler { zeile, code }
        })
    }
}

/// The program under Windows, steps 0 to 2 of 16.8: the hardening of the library search as the first statement, the call without
/// an argument, then the frame of the service. Started by anything else than the service control manager, the frame writes its
/// line and ends with 69.
#[must_use]
pub fn programm() -> ExitCode {
    if let Some(code) = dllsuche::haerten("werkbank-stelle") {
        return ExitCode::from(code);
    }
    if std::env::args_os().len() != 1 {
        #[allow(
            clippy::print_stderr,
            reason = "the operating log of the point is stderr (section 13.3)"
        )]
        {
            eprintln!("werkbank-stelle: aufruf");
        }
        return ExitCode::from(64);
    }
    dienstrahmen::sys::starten_frei(&STELLE)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use winsys::Art;

    use super::{Eigene, SpeicherAuf, kernabbild_schritt};
    use crate::huelle::speicher::Zufall;

    /// An own folder in the temporary folder, made by `winsys::eigen_anlegen` as the installer makes the data folders of the point,
    /// removed with its files at the end. The temporary folder is taken by its long path: `TEMP` may name it with a short 8.3 name,
    /// and the store rightly refuses such a path as redirected (`winsys::nicht_umgelenkt`), as it refuses it in operation.
    struct Probeordner(PathBuf);

    impl Probeordner {
        fn neu() -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let tmp = std::env::temp_dir();
            let tmp = Path::new(tmp.to_str().expect("text").trim_end_matches('\\'));
            let griff = winsys::ordner_oeffnen(tmp).expect("temp folder");
            let lang = winsys::kanonisch(&griff).expect("canonical temp folder");
            drop(griff);
            let pfad = PathBuf::from(lang.strip_prefix(r"\\?\").expect("prefix"))
                .join(format!("stelle-speicher-{}-{nanos}", std::process::id()));
            drop(winsys::eigen_anlegen(&pfad, Art::Ordner).expect("own folder"));
            Self(pfad)
        }
    }

    impl Drop for Probeordner {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn zufall() -> Zufall {
        Box::new(|| {
            let mut b = [0_u8; 32];
            getrandom::fill(&mut b).ok()?;
            Some(b)
        })
    }

    /// The first start (contract 9, section 4): in an empty own folder the store makes `schluessel.json`, `zuordnung.json` and
    /// `zuordnung.sperre` and opens in the same run; a person gets a pseudonym under the lock. A second open reads the same files
    /// and gives the same pseudonym.
    #[test]
    fn der_speicher_oeffnet_im_lauf_der_ihn_anlegt() {
        let ordner = Probeordner::neu();
        let erst = SpeicherAuf::oeffnen(Eigene::oeffnen(&ordner.0).expect("folder"), zufall(), 1)
            .expect("the first open makes and opens the store");
        let (ps, neu) = erst.person("a", 2).expect("a new person");
        assert!(neu);
        drop(erst);
        let wieder = SpeicherAuf::oeffnen(Eigene::oeffnen(&ordner.0).expect("folder"), zufall(), 3)
            .expect("the second open reads the store");
        assert_eq!(wieder.person("a", 4), Ok((ps, false)));
        for name in ["schluessel.json", "zuordnung.json", "zuordnung.sperre"] {
            assert!(ordner.0.join(name).is_file(), "{name}");
        }
    }

    /// Step 3 of 16.8 (contract stelle, 16.2 "Speicherabbild"; promise W15 of `windows-einschluss`): only `DumpCount` as `REG_DWORD`
    /// 0 lets the program start; the key missing, another type, another value and a failed exclusion each end with 5 and the fixed
    /// code. The decision on the key is `winsys::dumpcount_urteil`, the same for every program.
    #[test]
    fn der_schluessel_localdumps_muss_dumpcount_0_tragen() {
        let schritt = |g| kernabbild_schritt(winsys::dumpcount_urteil(g));
        assert_eq!(
            schritt(Ok((winsys::REG_DWORD, vec![0, 0, 0, 0]))),
            Ok(()),
            "DumpCount 0 as REG_DWORD starts"
        );
        assert_eq!(
            schritt(Err(2)),
            Err((5, "kernabbild.localdumps_fehlt")),
            "the key is missing"
        );
        assert_eq!(
            schritt(Ok((1, b"0\0".to_vec()))),
            Err((5, "kernabbild.localdumps_typ")),
            "another type"
        );
        assert_eq!(
            schritt(Ok((winsys::REG_DWORD, vec![1, 0, 0, 0]))),
            Err((5, "kernabbild.localdumps_wert")),
            "another value"
        );
        assert_eq!(
            kernabbild_schritt(Err(winsys::Kernabbildfehler::WerAusschluss)),
            Err((5, "kernabbild.wer_ausschluss")),
            "the exclusion of Windows Error Reporting failed"
        );
        assert_eq!(kernabbild_schritt(Ok(())), Ok(()));
    }
}

//! The service part under Windows (contract 8, section 17a.10, point 3): the frame `dienstrahmen::sys::starten_frei`, the steps of
//! [`super::start`] with the calls of `winsys` and `peerkanal`, the pipe `\\.\pipe\wb-modellweg` (point 4), one connection per
//! thread after [`super::verbindung`], the client to `\\.\pipe\wb-halter` with the check of its owner, and the chain of the
//! session (point 7). No `unsafe` here: every call of the system goes through `winsys`, `peerkanal` and `dienstrahmen`.
//!
//! The folder of the chain is opened with `winsys::protokoll_oeffnen` for the person of the pipe: owner, list and kind are checked on
//! the open handle, and the handle is held until the connection ends, so the line goes into the folder that was checked.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use dienstrahmen::ereignis::Ereignistyp;
use dienstrahmen::sys::{FreierDienst, Halt, Lauf, protokoll_ereignis_von};
use peerkanal::{
    Annahme, Aufrufergrund, ClientVorgabe, Erlaubnis, Erwartet, Kanalname, Kennung, Server,
    ServerVorgabe,
};
use winsys::{Art, Sid, Zugriff};

use super::datei::{self, Dateilage, Dienstoeffner};
use super::grenze::{Entscheid, Grenze};
use super::regeln::Regeln;
use super::start::{self, Bereit, Startfehler, System, Systemfehler, UNKONFIGURIERT};
use super::verbindung::{
    self, Ende, FRISTEN, HalterLage, Halterweg, Kette, Leitung, Schreibfehler, Umgebung,
};
use super::zeilen::{
    DIENST, HALTER_DIENST, HALTER_PIPE, INSTANZEN, JE_SID, PIPE, Sitzung, ZeileDienstteil,
};
use crate::anlauf;
use crate::protokoll::KopfZeile;

/// The source of the events (point 3, "Ereignisse").
const QUELLE: &str = "wb-modellweg";
/// The limit of the connection to the holder: the wait for a free instance and the hello.
const HALTER_FRIST: Duration = Duration::from_secs(5);
/// After the stop: open requests end within this time with a break (point 3, "Halt").
const STOP_FRIST: Duration = Duration::from_millis(8000);
/// The step of the main thread while it waits for the stop.
const HALT_TAKT: Duration = Duration::from_millis(100);

fn melden(typ: Ereignistyp, id: u32, text: &str) {
    let _ = protokoll_ereignis_von(QUELLE, typ, id, text);
}

/// The service part as a service of the frame without a pipe of the frame; its pipe comes from `peerkanal` (step 4).
struct Dienstteil;

static DIENSTTEIL: Dienstteil = Dienstteil;

impl FreierDienst for Dienstteil {
    const NAME: &'static str = DIENST;

    fn laufen(&self, lauf: &Lauf) -> Result<(), dienstrahmen::Startfehler> {
        dienen(lauf).inspect_err(|f| melden(Ereignistyp::Fehler, 1, &f.zeile))
    }
}

/// The program `modellweg.exe --dienstteil`: the frame of the service. Started by anything else than the service control
/// manager, it writes one line and ends with 69.
#[must_use]
pub fn lauf() -> ExitCode {
    dienstrahmen::sys::starten_frei(&DIENSTTEIL)
}

/// The switch of `main`: with [`super::OPTION`] as the first argument the program is the service part ([`lauf`]), with
/// anything else `None`, and `main` goes on as before. The comparison stands here, in a file the mutation gate leaves out
/// for Linux (`.cargo/mutants.toml`), so that `main` holds no operator that Linux never compiles.
#[must_use]
pub fn als_dienst(args: &[std::ffi::OsString]) -> Option<ExitCode> {
    if args.first().is_some_and(|a| a == super::OPTION) {
        Some(lauf())
    } else {
        None
    }
}

fn rahmenfehler(f: Startfehler) -> dienstrahmen::Startfehler {
    dienstrahmen::Startfehler {
        zeile: f.zeile(),
        code: f.exit(),
    }
}

/// The calls of the system for the start.
struct Echt;

impl System for Echt {
    fn eigene_sid(&self) -> Result<String, Systemfehler> {
        winsys::eigene_sid()
            .map(|s| s.text())
            .map_err(|_| Systemfehler)
    }

    fn konto_sid(&self, name: &str) -> Option<String> {
        winsys::konto_sid(name).ok().map(|s| s.text())
    }

    fn halter_json(&self, eigen: &str, max: usize) -> Result<Vec<u8>, Systemfehler> {
        // the readers of halter.json: the holder and this service (holder contract, section 2.2a, with the list of readers)
        let halter = peerkanal::Sid::dienst(HALTER_DIENST).map_err(|_| Systemfehler)?;
        let leser = [
            Sid::aus_text(halter.als_str()).map_err(|_| Systemfehler)?,
            Sid::aus_text(eigen).map_err(|_| Systemfehler)?,
        ];
        let datei = start::halter_json_pfad(&winsys::programmdaten().map_err(|_| Systemfehler)?);
        let ordner = datei.parent().ok_or(Systemfehler)?;
        winsys::eltern_oeffnen(ordner.parent().ok_or(Systemfehler)?).map_err(|_| Systemfehler)?;
        winsys::verwaltet_oeffnen_leser(ordner, Art::Ordner, &leser).map_err(|_| Systemfehler)?;
        let f = winsys::verwaltet_oeffnen_leser(&datei, Art::Datei, &leser)
            .map_err(|_| Systemfehler)?;
        let mut bytes = Vec::new();
        f.take(u64::try_from(max).unwrap_or(u64::MAX).saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|_| Systemfehler)?;
        Ok(bytes)
    }

    fn halter_pruefen(&self) -> Result<(), HalterLage> {
        HalterPipe::neu()
            .ok_or(HalterLage::Fehlt)?
            .verbinden()
            .map(drop)
    }
}

/// A connection of `peerkanal` as a stream of the pipe.
struct Pipe(peerkanal::Verbindung);

impl Read for Pipe {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.read(b)
    }
}

impl Write for Pipe {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(b)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Leitung for Pipe {
    fn lesefrist(&mut self, frist: Option<Duration>) {
        self.0.lesefrist(frist);
    }
}

/// The way to `\\.\pipe\wb-halter`: `peerkanal` checks the owner against the SID of `NT SERVICE\wb-halter` before any byte;
/// [`verbindung::bedienen`] checks it once more on the returned owner.
struct HalterPipe {
    vorgabe: ClientVorgabe,
    soll: String,
}

impl HalterPipe {
    fn neu() -> Option<Self> {
        let sid = peerkanal::Sid::dienst(HALTER_DIENST).ok()?;
        Some(Self {
            soll: sid.als_str().to_owned(),
            vorgabe: ClientVorgabe {
                name: Kanalname::neu(HALTER_PIPE).ok()?,
                erwartet: Erwartet::Windows { sid },
                frist: HALTER_FRIST,
                unix_ordner: None,
            },
        })
    }
}

impl Halterweg for HalterPipe {
    type Leitung = Pipe;

    fn verbinden(&self) -> Result<(Pipe, Option<String>), HalterLage> {
        match peerkanal::verbinden(&self.vorgabe) {
            Ok(v) => {
                let besitzer = v.peer().sid.clone();
                Ok((Pipe(v), besitzer))
            }
            Err(f) => Err(match f.code {
                peerkanal::Code::FalscherServer | peerkanal::Code::ServerUnmessbar => {
                    HalterLage::Unecht
                }
                _ => HalterLage::Fehlt,
            }),
        }
    }

    fn besitzer_soll(&self) -> &str {
        &self.soll
    }
}

/// The chain of the session: `<protokoll>/gateway-<JJJJ-MM>.jsonl` with the lock of contract 5 (section 8, point 4).
struct Sitzungskette;

impl Kette for Sitzungskette {
    type Griff = std::fs::File;

    fn oeffnen(&self, ordner: &str, sid: &str) -> Option<std::fs::File> {
        // `Fehler::Fremd` (another owner) and every other error refuse the folder: `mw.protokoll_fremd`, fail closed
        let person = Sid::aus_text(sid).ok()?;
        winsys::protokoll_oeffnen(Path::new(ordner), &person).ok()
    }

    fn schreiben(
        &self,
        ordner: &std::fs::File,
        s: &Sitzung,
        z: &ZeileDienstteil,
    ) -> Result<(), Schreibfehler> {
        let zeile = KopfZeile {
            zeit_ms: anlauf::jetzt_ms(),
            betriebsart: "kopf-einsetzen".to_owned(),
            route: s.route.clone(),
            sitzung: s.sitzung.clone(),
            ziel: z.ziel.clone(),
            methode: z.methode.clone(),
            pfadregel: z.pfadregel.clone(),
            kopf: z.kopf.map(str::to_owned),
            ergebnis: z.ergebnis.to_owned(),
            grund: Some(z.grund.to_owned()),
            status: Some(u32::from(z.status)),
            pfad: z.pfad.clone(),
            host: z.host.clone(),
        };
        // every file of the chain through the checks of 17a.9, question 3 (no reparse point, `CREATE_NEW`, the handle in the
        // folder with one link, its owner and its inherited list); a refusal is `mw.protokoll_fremd`, fail closed
        let ordnerpfad = Path::new(&s.protokoll);
        let oeffner = Dienstoeffner::neu(
            |pfad: &Path, zugriff: Zugriff| {
                let name = datei_name(pfad)?;
                winsys::protokoll_datei_oeffnen(ordnerpfad, name, zugriff).map_err(datei::lage)
            },
            |pfad: &Path, zugriff: Zugriff| {
                let name = datei_name(pfad)?;
                winsys::protokoll_datei_anlegen(ordner, ordnerpfad, name, zugriff)
                    .map_err(datei::lage)
            },
        );
        datei::kopf_anhaengen(&oeffner, ordnerpfad, &zeile)
    }
}

/// The name of a file of the chain: the writer of contract 5 joins it to the folder of the session; a path without a name in
/// UTF-8 is a fault of the system (fail closed).
fn datei_name(pfad: &Path) -> Result<&str, Dateilage> {
    pfad.file_name()
        .and_then(|name| name.to_str())
        .ok_or(Dateilage::Fehler)
}

/// Step 4: the pipe over `peerkanal`, the first instance with `FILE_FLAG_FIRST_PIPE_INSTANCE`, 64 instances, each account of
/// `konten` without an app container (point 4). `peerkanal` refuses a token with an app container SID or with restricting SIDs
/// before the first byte.
fn pipe(regeln: &Regeln) -> Result<Server, Startfehler> {
    let intern = Startfehler::Allgemein(anlauf::Startfehler::Intern);
    let name = Kanalname::neu(PIPE).map_err(|_| intern)?;
    let mut erlaubt = Vec::new();
    for sid in &regeln.konten {
        erlaubt.push(Erlaubnis::Windows {
            sid: peerkanal::Sid::neu(sid).map_err(|_| intern)?,
            appcontainer_sid: None,
        });
    }
    Server::anlegen(ServerVorgabe::neu(name, erlaubt, INSTANZEN))
        .map_err(|e| start::pipe_fehler(e.code.als_str()))
}

/// The course of the service: stage 0, the core image step, the call, steps 2 and 3, the pipe, `SERVICE_RUNNING`, the server
/// until the stop; or in the start form `SERVICE_RUNNING` without a pipe, the warning, the wait for the stop.
fn dienen(lauf: &Lauf) -> Result<(), dienstrahmen::Startfehler> {
    // stage 0 and step 1 (the core image step of winsys, `LocalDumps\modellweg.exe`): before any file and any pipe
    let mut zeilen = Vec::new();
    if let Err(code) =
        anlauf::anfang_windows(std::env::var_os, winsys::kernabbild_abschirmen, &mut zeilen)
    {
        return Err(dienstrahmen::Startfehler {
            zeile: String::from_utf8_lossy(&zeilen).trim_end().to_owned(),
            code,
        });
    }
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    start::aufruf(&args).map_err(rahmenfehler)?;
    let bereit = start::starten(&Echt).map_err(rahmenfehler)?;
    let halt = lauf.halt();
    let Bereit::Pipe { regeln, .. } = bereit else {
        lauf.laeuft();
        melden(Ereignistyp::Warnung, 1, UNKONFIGURIERT);
        while !halt.gestoppt(0) {
            std::thread::sleep(HALT_TAKT);
        }
        return Ok(());
    };
    let server = Arc::new(pipe(&regeln).map_err(rahmenfehler)?);
    let halter = Arc::new(
        HalterPipe::neu()
            .ok_or_else(|| rahmenfehler(Startfehler::Allgemein(anlauf::Startfehler::Intern)))?,
    );
    lauf.laeuft();
    annehmen(&server, &Arc::new(regeln), &halter, halt);
    Ok(())
}

/// One open connection; counts while it lives.
struct Offen<'a>(&'a AtomicUsize);

impl Drop for Offen<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The server: one thread per instance waits in `annehmen`; the limit per person is taken before the hello goes back. After the
/// stop no new connection is served, and the open ones get [`STOP_FRIST`].
fn annehmen(server: &Arc<Server>, regeln: &Arc<Regeln>, halter: &Arc<HalterPipe>, halt: Halt) {
    let offen = Arc::new(AtomicUsize::new(0));
    let grenze = Grenze::neu(usize::from(INSTANZEN), JE_SID);
    for _ in 0..INSTANZEN {
        let (server, regeln, halter, offen, grenze) = (
            Arc::clone(server),
            Arc::clone(regeln),
            Arc::clone(halter),
            Arc::clone(&offen),
            grenze.clone(),
        );
        let _ = std::thread::Builder::new().spawn(move || {
            while !halt.gestoppt(0) {
                let schritt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    faden_schritt(&server, &regeln, &halter, &grenze, &offen, halt);
                }));
                if schritt.is_err() {
                    melden(
                        Ereignistyp::Fehler,
                        2,
                        "mw.panik: Faden der Pipe, Ende mit 70",
                    );
                    std::process::exit(i32::from(dienstrahmen::PANIK));
                }
            }
        });
    }
    while !halt.gestoppt(0) {
        std::thread::sleep(HALT_TAKT);
    }
    let ende = Instant::now() + STOP_FRIST;
    while offen.load(Ordering::SeqCst) > 0 && Instant::now() < ende {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// One accepted connection of one thread.
fn faden_schritt(
    server: &Server,
    regeln: &Regeln,
    halter: &HalterPipe,
    grenze: &Grenze,
    offen: &AtomicUsize,
    halt: Halt,
) {
    let v = match server.annehmen() {
        Ok(Annahme::Vorlaeufig(v)) => v,
        Ok(Annahme::Abgewiesen(_)) => return,
        Err(_) => {
            std::thread::sleep(HALT_TAKT);
            return;
        }
    };
    // the SID comes from the pipe, never from a line (B3); `peerkanal` let only the accounts of `konten` through
    let Some(sid) = v.peer().sid.clone() else {
        return;
    };
    if halt.gestoppt(0) {
        return;
    }
    let (entscheid, platz) = grenze.nehmen(&sid);
    if entscheid != Entscheid::Angenommen {
        // the 33rd connection of a SID: closed without an answer and without a line (decision c)
        if let Ok(k) = Kennung::neu("je-sid") {
            let _ = v.ablehnen(Aufrufergrund(k));
        }
        return;
    }
    let Ok(verbindung) = v.bestaetigen() else {
        return;
    };
    offen.fetch_add(1, Ordering::SeqCst);
    let _offen = Offen(offen);
    let gestoppt = move || halt.gestoppt(0);
    let u = Umgebung {
        regeln,
        halter,
        kette: &Sitzungskette,
        fristen: FRISTEN,
        halt: &gestoppt,
    };
    let _: Ende = verbindung::bedienen(&mut Pipe(verbindung), &sid, &u);
    drop(platz);
}

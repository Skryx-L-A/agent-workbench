//! `werkbank-halter`: the process shell of the holder (section 2.1, start steps 0 to 4, then the accept loop; under Windows steps 0 to
//! 4 of section 2.2a as a service of the frame `dienstrahmen`, then the server over the pipe).
//!
//! Seams for tests (`WB_HALTER_KONFIG`, `WB_HALTER_KONFIG_EIGNER`, `WB_HALTER_PASSWD`, `WB_HALTER_GROUP`,
//! `WB_HALTER_NSSWITCH`, `WB_HALTER_LAUFZEIT`) exist only in the test build (feature `pruefbau`) and count there
//! only with `WB_TESTUMGEBUNG=1`. The delivered build never reads them; its paths are fixed.

#[cfg(not(windows))]
use std::io::Write;
use std::process::ExitCode;

// Under Windows the line of an end of the start goes to stderr through the frame of the service.
#[cfg(not(windows))]
fn zeile(text: &str) {
    let mut e = std::io::stderr();
    let _ = writeln!(e, "{text}");
    let _ = e.flush();
}

// One `main` with the choice inside: cargo-mutants reads the source as text, so a second `main` for another platform
// would give mutants that no test on the machine of the gate can catch.
fn main() -> ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-halter") {
        return ExitCode::from(code);
    }
    #[cfg(target_os = "linux")]
    let code = linux::lauf();
    // Windows: the frame of the service; in it steps 0 to 4 (section 2.2a), then the server over the pipe
    #[cfg(windows)]
    let code = windows::lauf();
    // macOS (keychain) follows (OPEN)
    #[cfg(not(any(target_os = "linux", windows)))]
    let code = {
        let f = halter::code::Startfehler::Intern;
        zeile(&f.zeile());
        ExitCode::from(f.teile().0)
    };
    code
}

#[cfg(target_os = "linux")]
mod linux {
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use halter::code::Startfehler;
    use halter::dienst::{self, Dienst};
    use halter::pipe;
    use halter::start::{self, Orte};

    use super::zeile;

    fn ende(f: Startfehler) -> ExitCode {
        zeile(&f.zeile());
        ExitCode::from(f.teile().0)
    }

    // One `orte` with the choice inside, as in `main`: a function behind `cfg` would give mutants that the run without
    // the feature cannot catch. The test build reads the seams through `Orte::aus_naht`; the delivered build never
    // reads them.
    fn orte() -> Orte {
        #[cfg(feature = "pruefbau")]
        let o = Orte::aus_naht(|n: &str| std::env::var_os(n));
        #[cfg(not(feature = "pruefbau"))]
        let o = Orte::fest();
        o
    }

    pub fn lauf() -> ExitCode {
        // step 0, before any read
        match kernabbild::abschirmen() {
            Ok(a) => {
                if let Some(h) = a.hinweis {
                    zeile(h.text());
                }
            }
            Err(_) => return ende(Startfehler::Kernabbild),
        }
        // step 1: no argument besides the name of the program
        if std::env::args_os().len() != 1 {
            return ende(Startfehler::Aufruf);
        }
        let uid = rustix::process::getuid().as_raw();
        let orte = orte();
        // files and folders of the holder are its own only
        rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
        // SIGTERM and SIGINT are taken over before the socket exists: a signal the moment the socket is there ends the
        // holder through the loop below, which removes the socket, never by the signal with the socket left
        let halt = Arc::new(AtomicBool::new(false));
        for sig in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
            if signal_hook::flag::register(sig, Arc::clone(&halt)).is_err() {
                return ende(Startfehler::Intern);
            }
        }
        let bereit = match start::starten(&orte, uid) {
            Ok(b) => b,
            Err(f) => {
                // decision of the orchestrator, 28.11.2026: a level writable for a group that is not the private group
                // gets the remedy with its paths in the same line
                if f == Startfehler::AblageRechte
                    && let Some(abhilfe) = start::ablage_abhilfe(&orte, uid)
                {
                    zeile(&format!("{}; Abhilfe: {abhilfe}", f.zeile()));
                    return ExitCode::from(f.teile().0);
                }
                return ende(f);
            }
        };
        let start::Bereit {
            konfig,
            rollen,
            ablage,
            kette,
            hoerer,
            socket: _,
            socket_id,
            ordner,
        } = bereit;
        // from here on the socket exists: its guard removes it once, at the end of the run or while a panic unwinds
        // (Entscheid des Orchestrators, 03.12.2026)
        let weg = start::Socketweg::neu(ordner, socket_id);
        let haltende = Arc::new(pipe::Haltende::neu(Arc::<AtomicBool>::clone(&halt)));
        // a panic of the main path is caught: the line of the accept loop once (not after a thread already called the end),
        // the socket is gone, the code is 70
        let code = haltende.abfangen(|| {
            if hoerer.set_nonblocking(true).is_err() {
                drop(weg);
                let f = Startfehler::Intern;
                zeile(&f.zeile());
                return f.teile().0;
            }
            let d = Arc::new(Dienst::neu(
                konfig,
                ablage,
                uid,
                dienst::jetzt_ms(),
                rollen,
                kette,
                dienst::jetzt_ms,
            ));
            // the own query of `GET /models` in a thread of its own (section 4, "Eigene Abfrage"), the accept loop, the
            // removal of the socket; a panic in the query or in a thread of a connection sets the stop, and the code is then
            // 70 (Entscheid des Orchestrators, 03.12.2026)
            start::dienen(
                &d,
                Arc::<Dienst>::clone(&d) as Arc<dyn dienst::Abfrage + Send>,
                &hoerer,
                weg,
                &halt,
                &haltende,
                halter::eigenabfrage::TAKT,
            )
        });
        ExitCode::from(code)
    }
}

#[cfg(windows)]
mod windows {
    use std::collections::BTreeSet;
    use std::io::{self, Write};
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use dienstrahmen::sys::{FreierDienst, Halt, Lauf, protokoll_ereignis_von};
    use halter::ablage_windows;
    use halter::code::Startfehler;
    use halter::dienst::{self, Dienst};
    use halter::ereignis::{self, Ereignis};
    use halter::pipe::{self, Haltesignal, Panikende, Pipe, Prozessende, SidRollen};
    use halter::start_windows::{self, Bereit, Echt, Orte};

    /// One event of the holder in the Application log (section 2.2a, "Ereignisprotokoll"). A failed write changes no decision of
    /// the holder; only the event is missing.
    fn melden(e: &Ereignis) {
        let _ = protokoll_ereignis_von(ereignis::QUELLE, e.typ, ereignis::ID, &e.text);
    }

    /// The journal under Windows: each line on stderr, then as a warning in the event log.
    fn journal(z: &[u8]) {
        dienst::journal_stderr(z);
        melden(&ereignis::zeile(z));
    }

    /// The journal as a writer for the start form: one write is one line.
    struct Journal;

    impl Write for Journal {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            journal(b);
            Ok(b.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The stop of the frame as the signal of the server (section 2.2a, "Dienstrahmen"; OPEN 41, closed): set at Stop and
    /// Shutdown, when the handler of the frame signals its stop event.
    struct Stopsignal(Halt);

    impl Haltesignal for Stopsignal {
        fn gesetzt(&self) -> bool {
            self.0.gestoppt(0)
        }
    }

    /// The holder as a service of the frame without a pipe of the frame: its pipe comes from `peerkanal` (step 4).
    struct Halter;

    static HALTER: Halter = Halter;

    impl FreierDienst for Halter {
        const NAME: &'static str = start_windows::DIENST;

        fn laufen(&self, lauf: &Lauf) -> Result<(), dienstrahmen::Startfehler> {
            dienen(lauf).map_err(|f| {
                // the line goes to stderr through the frame, the event (type error) from here
                melden(&ereignis::abbruch(f));
                ereignis::rahmenfehler(f)
            })
        }
    }

    /// Step 4: the pipe `\\.\pipe\wb-halter` over `peerkanal`, the first instance with `FILE_FLAG_FIRST_PIPE_INSTANCE`, 64
    /// instances, the persons of `konten` and the services of the roles, each without an app container (section 2.2).
    fn pipe(b: &Bereit) -> Result<peerkanal::Server, Startfehler> {
        let name =
            peerkanal::Kanalname::neu(start_windows::PIPE).map_err(|_| Startfehler::Intern)?;
        let mut erlaubt = Vec::new();
        for sid in start_windows::erlaubte_sids(b) {
            let sid = peerkanal::Sid::neu(&sid).map_err(|_| Startfehler::Intern)?;
            erlaubt.push(peerkanal::Erlaubnis::Windows {
                sid,
                appcontainer_sid: None,
            });
        }
        let v = peerkanal::ServerVorgabe::neu(name, erlaubt, start_windows::INSTANZEN);
        peerkanal::Server::anlegen(v).map_err(|e| start_windows::pipe_fehler(&e.code.to_string()))
    }

    /// The program under Windows: the frame of the service (`dienstrahmen::sys::starten_frei`, section 2.2a, "Dienstrahmen").
    /// Started by anything else than the service control manager, it writes one line and ends with 69.
    pub fn lauf() -> ExitCode {
        dienstrahmen::sys::starten_frei(&HALTER)
    }

    /// The course of the service: steps 0 to 4, `SERVICE_RUNNING`, the server until the stop; or in the start form
    /// `SERVICE_RUNNING` without a pipe, the line, the wait for the stop. An error ends the start before `SERVICE_RUNNING`.
    fn dienen(lauf: &Lauf) -> Result<(), Startfehler> {
        // step 0, before any read: the core image step of winsys (exclusion from Windows Error Reporting, DumpCount 0 under
        // LocalDumps\wb-halter.exe; section 2.2a, "Speicherabbild")
        if winsys::kernabbild_abschirmen().is_err() {
            return Err(Startfehler::Kernabbild);
        }
        // step 1: no argument besides the name of the program
        if std::env::args_os().len() != 1 {
            return Err(Startfehler::Aufruf);
        }
        // %ProgramData% as the system names it, never from the environment: the raw value of the registry with the drive of the
        // folder of Windows (winsys::programmdaten; decision of the orchestrator, 02.12.2026). The level and every entry below it
        // must lie on the volume of the folder of Windows; winsys checks it at each open handle (winsys::Fehler::Volume).
        let programmdaten = winsys::programmdaten().map_err(|_| Startfehler::Intern)?;
        // steps 2 and 3
        let bereit = start_windows::starten(&Echt, &Orte::unter(&programmdaten))?;
        let halt = Stopsignal(lauf.halt());
        // the start form (section 2.2a, "Startform"): no pipe, serves nobody, one line, then waiting for the stop
        if start_windows::weiter(&bereit) == start_windows::Weiter::Startform {
            lauf.laeuft();
            start_windows::startform_halten(
                &mut Journal,
                &halt,
                std::time::Duration::from_millis(100),
            );
            return Ok(());
        }
        // step 4
        let server = pipe(&bereit)?;
        let orte = Orte::unter(&programmdaten);
        let Bereit { konfig, rollen, .. } = bereit;
        let konten: BTreeSet<String> = konfig.konten.keys().cloned().collect();
        let speicher =
            ablage_windows::Windows::neu(Echt, orte.geheim(), orte.modellwahl(), konten.clone());
        let mut d = Dienst::mit_speicher(
            konfig,
            Box::new(speicher),
            dienst::jetzt_ms(),
            orte.protokoll(),
            dienst::jetzt_ms,
        );
        d.journal = journal;
        let d = Arc::new(d);
        let rollen = Arc::new(SidRollen::neu(konten, rollen));
        // a caught panic in a thread of the pipe or of the own query ends the process with 70 (section 2.2a, "Dienstrahmen",
        // point 7)
        let panikende: Arc<dyn Panikende> = Arc::new(Prozessende);
        // the own query of `GET /models` in a thread of its own, per account (section 4, "Eigene Abfrage"); it starts no new
        // query once the server has ended
        let ende = Arc::new(AtomicBool::new(false));
        let (d2, ende2, panikende2) = (Arc::clone(&d), Arc::clone(&ende), Arc::clone(&panikende));
        let _ = std::thread::Builder::new().spawn(move || {
            pipe::eigenabfrage_faden(&*d2, &ende2, halter::eigenabfrage::TAKT, &*panikende2);
        });
        // `SERVICE_RUNNING` after step 4 and before the server; from then on the handler of the frame takes stop and shutdown
        lauf.laeuft();
        let signal: Arc<dyn Haltesignal> = Arc::new(halt);
        pipe::annehmen_pipe(
            &d,
            &Arc::new(Pipe(server)),
            &rollen,
            &signal,
            &panikende,
            usize::from(start_windows::INSTANZEN),
        );
        ende.store(true, Ordering::Relaxed);
        Ok(())
    }
}

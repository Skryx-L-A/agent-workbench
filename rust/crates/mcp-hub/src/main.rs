//! `werkbank-mcp-hub` (contract `mcp-hub`, sections 2 to 7): the MCP hub of one session.
//!
//! `werkbank-mcp-hub --start <datei>` reads the start file, reads the list of every server through the key holder, then
//! speaks MCP with the harness on stdio (one JSON-RPC message per line). It reads the lists every 300 s anew and tells the
//! harness of a change. A call waits for the decision point in its own thread, so `ping` and other lines keep their answer.
//!
//! `werkbank-mcp-hub --start <datei> --neu-bewerten <server>` is the review of a changed list (section 4, point 6): the
//! waiting list of the server becomes its pin. It speaks no MCP.
//!
//! Exit codes: 0 at the end of stdin; 78 for a start file outside the form or a folder `stand` that is not the own one
//! (`hub.start_ungueltig`), and under Linux for a Landlock domain that is missing or not fully enforced
//! (`hub.einschraenkung_fehlt`, `mcp_hub::einschraenkung`); 1 for a review without a waiting list or with a broken one.

use std::process::ExitCode;

#[cfg(unix)]
mod lauf {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Instant;

    use mcp_hub::hub::{self, Ausgang, Halter, Hub, Schritt, Stelle};
    use mcp_hub::klient::{self, HalterKlient, StelleKlient};
    use mcp_hub::start::{self, START_MAX};
    use serde_json::Value;

    /// Longest line of the harness.
    const ZEILE_MAX: usize = 33_554_432;

    enum Ereignis {
        Zeile(Vec<u8>),
        ZuLang,
        Ende,
        Fertig(Box<Ausgang>, String),
    }

    fn melden(text: &str) {
        let mut e = std::io::stderr().lock();
        let _ = e.write_all(text.as_bytes());
        let _ = e.write_all(b"\n");
    }

    fn ungueltig() -> ExitCode {
        melden("hub.start_ungueltig: Startdatei ungueltig");
        ExitCode::from(78)
    }

    fn uhr_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|d| i64::try_from(d.as_millis()).ok())
            .unwrap_or(0)
    }

    /// The folder `stand`: a folder, no link, of the own uid, mode exactly 0700 (section 2).
    fn stand_gut(p: &Path, uid: u32) -> bool {
        std::fs::symlink_metadata(p)
            .is_ok_and(|m| m.file_type().is_dir() && m.uid() == uid && m.mode() & 0o7777 == 0o700)
    }

    /// The folder of the key holder: fixed; in the test build only, with `WB_TESTUMGEBUNG=1`, from `WB_HUB_HALTER_ORDNER`.
    fn halter_ordner(uid: u32) -> PathBuf {
        #[cfg(feature = "pruefbau")]
        if std::env::var_os("WB_TESTUMGEBUNG").is_some_and(|v| v == "1")
            && let Some(o) = std::env::var_os("WB_HUB_HALTER_ORDNER")
        {
            return PathBuf::from(o);
        }
        klient::halter_ordner(uid)
    }

    fn senden(out: &mut impl Write, v: &Value) -> bool {
        let Ok(mut t) = serde_json::to_string(v) else {
            return false;
        };
        t.push('\n');
        out.write_all(t.as_bytes())
            .and_then(|()| out.flush())
            .is_ok()
    }

    /// The channel to the harness (section 9, "stdio der Einheit"): under the socket unit (`Accept=no`, `StandardInput=socket`)
    /// fd 0 is the listening socket, and the hub takes exactly one connection and speaks over it. Any other stdin (a pipe, a
    /// connected socket, a terminal) refuses `accept` at once, and the hub speaks over stdin and stdout.
    fn kanal() -> (Box<dyn Read + Send>, Box<dyn Write>) {
        use std::os::fd::AsFd;
        use std::os::unix::net::UnixListener;
        if let Ok(fd) = std::io::stdin().as_fd().try_clone_to_owned()
            && let Ok((strom, _)) = UnixListener::from(fd).accept()
            && let Ok(rein) = strom.try_clone()
        {
            return (Box::new(rein), Box::new(strom));
        }
        (Box::new(std::io::stdin()), Box::new(std::io::stdout()))
    }

    fn lesen(tx: &mpsc::Sender<Ereignis>, ein: Box<dyn Read + Send>) {
        let mut r = BufReader::new(ein);
        let grenze = u64::try_from(ZEILE_MAX).unwrap_or(u64::MAX) + 1;
        loop {
            let mut buf = Vec::new();
            let Ok(n) = (&mut r).take(grenze).read_until(b'\n', &mut buf) else {
                let _ = tx.send(Ereignis::Ende);
                return;
            };
            if n == 0 {
                let _ = tx.send(Ereignis::Ende);
                return;
            }
            if buf.last() == Some(&b'\n') {
                buf.pop();
                if buf.last() == Some(&b'\r') {
                    buf.pop();
                }
            } else if buf.len() > ZEILE_MAX {
                // the rest of the line is dropped
                loop {
                    let mut rest = Vec::new();
                    match (&mut r).take(grenze).read_until(b'\n', &mut rest) {
                        Ok(0) | Err(_) => {
                            let _ = tx.send(Ereignis::ZuLang);
                            let _ = tx.send(Ereignis::Ende);
                            return;
                        }
                        Ok(_) if rest.last() == Some(&b'\n') => break,
                        Ok(_) => {}
                    }
                }
                if tx.send(Ereignis::ZuLang).is_err() {
                    return;
                }
                continue;
            }
            if !buf.is_empty() && tx.send(Ereignis::Zeile(buf)).is_err() {
                return;
            }
        }
    }

    fn start_lesen(pfad: &Path, uid: u32) -> Option<start::Start> {
        let mut bytes = Vec::new();
        std::fs::File::open(pfad)
            .ok()?
            .take(u64::try_from(START_MAX).unwrap_or(u64::MAX) + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        let s = start::lesen(&bytes).ok()?;
        stand_gut(&s.stand, uid).then_some(s)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one loop holds the harness, the calls and the beat of the lists"
    )]
    pub fn haupt(args: &[String]) -> ExitCode {
        let Ok(uid) = peerkanal::eigene_uid() else {
            return ungueltig();
        };
        let (pfad, bewerten) = match args {
            [a, p] if a == "--start" => (p, None),
            [a, p, b, s] if a == "--start" && b == "--neu-bewerten" => (p, Some(s)),
            _ => return ungueltig(),
        };
        let Some(start) = start_lesen(Path::new(pfad), uid) else {
            return ungueltig();
        };
        // section 9, addendum of 19.12.2026: before any thread, any socket and any read of a list
        #[cfg(target_os = "linux")]
        if mcp_hub::einschraenkung::einschraenken(&start.stand).is_err() {
            melden("hub.einschraenkung_fehlt: Landlock fehlt oder greift nicht");
            return ExitCode::from(78);
        }
        if let Some(server) = bewerten {
            if !start.server.contains(server) {
                return ungueltig();
            }
            return match hub::neu_bewerten(&start.stand, server) {
                Ok(()) => ExitCode::SUCCESS,
                Err(code) => {
                    melden(code);
                    ExitCode::from(1)
                }
            };
        }
        let halter: Arc<dyn Halter> = Arc::new(HalterKlient::neu(&start, halter_ordner(uid), uid));
        let stelle: Arc<dyn Stelle> = Arc::new(StelleKlient::neu(start.stelle.clone()));
        let st = Arc::new(start.clone());
        let mut kern = Hub::neu(start, Box::new(melden));
        kern.alle_lesen(halter.as_ref());

        let (ein, mut out) = kanal();
        let (tx, rx) = mpsc::channel();
        let tx_lesen = tx.clone();
        std::thread::spawn(move || lesen(&tx_lesen, ein));
        let mut naechste = Instant::now() + hub::TAKT_LISTE;
        let mut offen = 0usize;
        let mut ende = false;
        while !(ende && offen == 0) {
            let warte = naechste.saturating_duration_since(Instant::now());
            let ereignis = match rx.recv_timeout(warte) {
                Ok(x) => x,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    naechste = Instant::now() + hub::TAKT_LISTE;
                    if kern.alle_lesen(halter.as_ref())
                        && let Some(note) = kern.geaendert()
                        && !senden(&mut out, &note)
                    {
                        break;
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            let gut = match ereignis {
                Ereignis::Zeile(zeile) => match kern.nachricht(&zeile) {
                    Schritt::Antworten(liste) => liste.iter().all(|x| senden(&mut out, x)),
                    Schritt::Aufrufen(aufruf) => {
                        offen += 1;
                        let (halter, stelle, st, tx) = (
                            Arc::clone(&halter),
                            Arc::clone(&stelle),
                            Arc::clone(&st),
                            tx.clone(),
                        );
                        std::thread::spawn(move || {
                            let aus = hub::aufrufen(
                                halter.as_ref(),
                                stelle.as_ref(),
                                &st,
                                &aufruf,
                                &uhr_ms,
                                &std::thread::sleep,
                            );
                            let _ = tx.send(Ereignis::Fertig(Box::new(aus), aufruf.server));
                        });
                        true
                    }
                },
                Ereignis::ZuLang => senden(
                    &mut out,
                    &hub::rpc_fehler(&Value::Null, -32700, "Parse error"),
                ),
                Ereignis::Fertig(aus, server) => {
                    offen = offen.saturating_sub(1);
                    let mut gut = senden(&mut out, &aus.antwort);
                    if aus.neu_lesen
                        && kern.liste_lesen(halter.as_ref(), &server)
                        && let Some(note) = kern.geaendert()
                    {
                        gut &= senden(&mut out, &note);
                    }
                    gut
                }
                Ereignis::Ende => {
                    ende = true;
                    true
                }
            };
            if !gut {
                break;
            }
        }
        ExitCode::SUCCESS
    }
}

#[cfg(unix)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    lauf::haupt(&args)
}

/// The hub under Windows (service `NT SERVICE\wb-hub`) is not built (contract `mcp-hub`, OPEN 3).
#[cfg(not(unix))]
fn main() -> ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set)
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-mcp-hub") {
        return ExitCode::from(code);
    }
    let _ = std::io::Write::write_all(
        &mut std::io::stderr(),
        b"hub.plattform: unter diesem System nicht gebaut\n",
    );
    ExitCode::from(78)
}

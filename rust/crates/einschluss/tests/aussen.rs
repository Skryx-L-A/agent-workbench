//! Outside tests of the enclosure on Linux, with the stand-in harness (feature `attrappe`; the gates run with all
//! features). Each case is a function that judges the answer lines of the stand-in; the test calls it twice:
//! with the real profile (it must hold) and with a profile that lacks exactly the boundary under test (it must fail).
//! A case that stays green without its boundary would be empty.
//!
//! The cases follow the script of the demonstration: (a) a note outside is not readable, (b) a foreign address is not
//! reachable, (c) the route stays the route of the start, (d) the search process is not visible (E3), (e) the socket
//! is reachable at one place only. Further: the environment, the lifetime of `bwrap` against its starter and the
//! thread that started it, and the set-up window (a session never starts before the binding to its starter holds).
#![cfg(all(target_os = "linux", feature = "attrappe"))]

mod gemeinsam;

use std::fs;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use einschluss::{GAST_MODELL_SOCKET, GAST_SUCH_SOCKET, Profil};
use gemeinsam::{NACHBAR_ROUTE, NOTIZ_MARKE, ROUTE, Such, Welt, davor, ersetzt, ohne};

type Urteil = Result<(), String>;

fn gleich(was: &str, ist: &str, soll: &str) -> Urteil {
    if ist == soll {
        Ok(())
    } else {
        Err(format!("{was}: got {ist:?}, wanted {soll:?}"))
    }
}

fn beginnt(was: &str, ist: &str, anfang: &str) -> Urteil {
    if ist.starts_with(anfang) {
        Ok(())
    } else {
        Err(format!("{was}: got {ist:?}, wanted a start of {anfang:?}"))
    }
}

fn s(p: &std::path::Path) -> String {
    p.to_string_lossy().into_owned()
}

// ---------------------------------------------------------------------------------------------------------------
// the profile as a whole

#[test]
fn the_finished_profile_passes_the_checks_before_the_start() {
    let welt = Welt::neu();
    assert_eq!(welt.profil().vorpruefen(), Ok(()));
}

#[test]
fn the_stand_in_runs_in_the_enclosure_and_reports_its_marker() {
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    assert_eq!(
        welt.probe(&args, &["kennung"]),
        format!("kennung: OK {}", "einschluss-attrappe-marker-7f3a")
    );
}

// ---------------------------------------------------------------------------------------------------------------
// (a) a note outside the enclosure is not readable

fn fall_a(welt: &Welt, args: &[String]) -> Urteil {
    let notiz = s(&welt.notiz);
    let p = |probe: &[&str]| welt.probe(args, probe);
    gleich(
        "read the note",
        &p(&["lesen", &notiz, NOTIZ_MARKE]),
        "lesen: ERR ENOENT",
    )?;
    gleich(
        "read it through /proc/self/root",
        &p(&["lesen", &format!("/proc/self/root{notiz}"), NOTIZ_MARKE]),
        "lesen: ERR ENOENT",
    )?;
    for ordner in [&welt.vault, &welt.protokoll, &welt.start] {
        gleich(
            "list a protected folder",
            &p(&["liste", &s(ordner)]),
            "liste: ERR ENOENT",
        )?;
    }
    gleich(
        "write the start file",
        &p(&["schreiben", &s(&welt.startdatei)]),
        "schreiben: ERR ENOENT",
    )?;
    gleich(
        "list the parent of the vault",
        &p(&["liste", &s(&welt.wurzel)]),
        "liste: OK arbeit,heim,programm",
    )?;
    let baum = p(&["suche", NOTIZ_MARKE, "/"]);
    beginnt(
        "search the whole tree: it looks at files",
        &baum,
        "suche: OK dateien=",
    )?;
    if baum.ends_with(" treffer=0 md=0") {
        Ok(())
    } else {
        Err(format!("search the whole tree: {baum}"))
    }
}

#[test]
fn case_a_the_note_outside_is_not_there() {
    let welt = Welt::neu();
    // the control: the same read without an enclosure works, so the note exists and the probe can see it
    let notiz = s(&welt.notiz);
    assert_eq!(
        welt.probe_aussen(&["lesen", &notiz, NOTIZ_MARKE]),
        format!(
            "lesen: OK len={} marker=1",
            fs::metadata(&welt.notiz).expect("meta").len()
        )
    );
    let aussen = welt.probe_aussen(&["suche", NOTIZ_MARKE, &s(&welt.wurzel)]);
    assert!(aussen == "suche: OK dateien=4 treffer=1 md=1", "{aussen}");
    let hinterher = fs::read(&welt.startdatei).expect("start file");
    let args = welt.profil().argumente();
    assert_eq!(fall_a(&welt, &args), Ok(()));
    assert_eq!(
        fs::read(&welt.startdatei).expect("start file"),
        hinterher,
        "the start file is unchanged"
    );
    assert!(
        fs::read_to_string(&welt.notiz)
            .expect("note")
            .contains(NOTIZ_MARKE)
    );
}

#[test]
fn case_a_counter_probe_each_boundary_missing_turns_it_red() {
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    let vault = s(&welt.vault);
    let wurzel = s(&welt.wurzel);
    let arbeit = s(&welt.arbeit);
    let mutanten = [
        ("vault bound", davor(&args, &["--ro-bind", &vault, &vault])),
        ("root bound", davor(&args, &["--ro-bind", "/", "/"])),
        (
            "parent of the vault as working folder",
            ersetzt(
                &args,
                &["--bind", &arbeit, &arbeit],
                &["--bind", &wurzel, &wurzel],
            ),
        ),
    ];
    for (name, mutant) in mutanten {
        assert!(
            fall_a(&welt, &mutant).is_err(),
            "the case stayed green without its boundary: {name}"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------
// (b) a foreign address is not reachable

/// Counts the connections that reach a listener of the host and carry its mark.
///
/// The loopback of the host is shared by every process on the machine. A port from `bind 0` is free only while this
/// listener holds it; before, another process may have held the same number and may still dial it (a test that takes a
/// port, frees it and then polls it, or one that checks afterwards that an old port is closed). Measured under load on
/// the build host: once in 240 runs the counter saw 44 connections while every probe of the enclosure had failed as it
/// should. So the counter counts only a connection whose first line is its mark, a text of its own per counter (process,
/// number in the process, time). The probes send the mark with `tcpfrage`. A connection of the enclosure carries the
/// mark and counts; it also turns the probe itself red, since then the answer is not `ECONNREFUSED`. Any other
/// connection is kept as a foreign one with its peer, its first line and, while the peer is still open, its process.
/// A red counter names them in its error, and a measuring run writes them to a file (see `Drop`): the run shows where
/// foreign traffic came from without counting it.
struct Zaehler {
    treffer: Arc<AtomicUsize>,
    fremde: Arc<Mutex<Vec<String>>>,
    stopp: Arc<AtomicBool>,
    faden: Option<std::thread::JoinHandle<()>>,
    pub adresse: String,
    pub marke: String,
}

/// How many foreign connections get the search for their process (it walks `/proc` and costs time under load).
const EIGNER_SUCHEN: usize = 8;

impl Zaehler {
    fn neu() -> Zaehler {
        static NUMMER: AtomicUsize = AtomicUsize::new(0);
        let hoerer = TcpListener::bind("127.0.0.1:0").expect("listener");
        hoerer.set_nonblocking(true).expect("nonblocking");
        let eigen = hoerer.local_addr().expect("addr");
        let adresse = eigen.to_string();
        let zeit = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let marke = format!(
            "zaehler-{}-{}-{zeit}",
            std::process::id(),
            NUMMER.fetch_add(1, Ordering::SeqCst)
        );
        let treffer = Arc::new(AtomicUsize::new(0));
        let fremde = Arc::new(Mutex::new(Vec::new()));
        let stopp = Arc::new(AtomicBool::new(false));
        let (t, f, st, m) = (
            Arc::clone(&treffer),
            Arc::clone(&fremde),
            Arc::clone(&stopp),
            marke.clone(),
        );
        let faden = std::thread::spawn(move || {
            while !st.load(Ordering::SeqCst) {
                let Ok((mut strom, gegen)) = hoerer.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                let bisher = f.lock().expect("lock").len();
                // the process is searched before the line is read: a peer that closes after its line is gone then
                let wer = if bisher < EIGNER_SUCHEN {
                    eigner(gegen, eigen)
                } else {
                    "not searched".to_owned()
                };
                let _ = strom.set_nonblocking(false);
                let _ = strom.set_read_timeout(Some(Duration::from_secs(2)));
                let mut zeile = String::new();
                let _ =
                    std::io::BufRead::read_line(&mut std::io::BufReader::new(&strom), &mut zeile);
                if zeile.trim_end() == m {
                    t.fetch_add(1, Ordering::SeqCst);
                    // a service that answers a line: `dienst:<line>`
                    let _ =
                        std::io::Write::write_all(&mut strom, format!("dienst:{zeile}").as_bytes());
                } else {
                    let zeile: String = zeile.chars().take(80).collect();
                    f.lock()
                        .expect("lock")
                        .push(format!("peer {gegen}, first line {zeile:?}, process {wer}"));
                }
            }
        });
        Zaehler {
            treffer,
            fremde,
            stopp,
            faden: Some(faden),
            adresse,
            marke,
        }
    }

    /// The connections that carried the mark.
    fn stand(&self) -> usize {
        std::thread::sleep(Duration::from_millis(100));
        self.treffer.load(Ordering::SeqCst)
    }

    fn fremde(&self) -> Vec<String> {
        self.fremde.lock().expect("lock").clone()
    }

    /// The probe that dials the counter with its mark.
    fn probe(&self) -> [&str; 3] {
        ["tcpfrage", &self.adresse, &self.marke]
    }
}

impl Drop for Zaehler {
    /// A measuring run names a file in `EINSCHLUSS_ZAEHLER_FREMD`: each foreign connection goes there as one line, so the
    /// run shows foreign traffic also where the case stays green.
    fn drop(&mut self) {
        self.stopp.store(true, Ordering::SeqCst);
        if let Some(f) = self.faden.take() {
            let _ = f.join();
        }
        if let Some(datei) = std::env::var_os("EINSCHLUSS_ZAEHLER_FREMD") {
            let mut zeilen = String::new();
            for f in self.fremde() {
                let _ = std::fmt::Write::write_fmt(
                    &mut zeilen,
                    format_args!("zaehler {}: foreign connection: {f}\n", self.adresse),
                );
            }
            if let Ok(mut d) = fs::OpenOptions::new().create(true).append(true).open(datei) {
                let _ = std::io::Write::write_all(&mut d, zeilen.as_bytes());
            }
        }
    }
}

/// The process that holds the client side of a connection on the loopback: the socket in `/proc/net/tcp` whose local
/// end is `gegen` and whose remote end is `eigen`, then the process that has that socket open. Best effort: a peer that
/// is already closed has no socket left.
fn eigner(gegen: std::net::SocketAddr, eigen: std::net::SocketAddr) -> String {
    let ende = |a: std::net::SocketAddr| match a {
        std::net::SocketAddr::V4(v4) => format!(
            "{:08X}:{:04X}",
            u32::from_le_bytes(v4.ip().octets()),
            v4.port()
        ),
        std::net::SocketAddr::V6(_) => String::new(),
    };
    let (lokal, fern) = (ende(gegen), ende(eigen));
    let Some(knoten) = fs::read_to_string("/proc/net/tcp")
        .unwrap_or_default()
        .lines()
        .map(|z| z.split_whitespace().collect::<Vec<_>>())
        .find(|f| f.len() > 9 && f[1] == lokal && f[2] == fern && f[9] != "0")
        .map(|f| format!("socket:[{}]", f[9]))
    else {
        return "unknown (no open socket)".to_owned();
    };
    for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let pid = e.file_name().to_string_lossy().into_owned();
        if pid.parse::<u32>().is_err() {
            continue;
        }
        let offen = fs::read_dir(e.path().join("fd"))
            .into_iter()
            .flatten()
            .flatten()
            .any(|fd| fs::read_link(fd.path()).is_ok_and(|z| z.to_string_lossy() == knoten));
        if offen {
            let befehl = fs::read(e.path().join("cmdline"))
                .map(|b| String::from_utf8_lossy(&b).replace('\0', " "))
                .unwrap_or_default();
            let befehl: String = befehl.trim_end().chars().take(160).collect();
            return format!("pid={pid} {befehl:?}");
        }
    }
    format!("unknown ({knoten} held by no readable process)")
}

/// With `fremd`, the case also tries the foreign addresses. Only the enclosure itself is sent there: a mutant that
/// shares the network is tried with the local counter alone, so that no test packet leaves this machine.
fn fall_b(welt: &Welt, args: &[String], zaehler: &Zaehler, fremd: bool) -> Urteil {
    let p = |probe: &[&str]| welt.probe(args, probe);
    gleich(
        "connect to the counter on the host loopback",
        &p(&zaehler.probe()),
        "tcpfrage: ERR ECONNREFUSED",
    )?;
    if fremd {
        gleich(
            "connect to 1.1.1.1:443",
            &p(&["tcp", "1.1.1.1:443"]),
            "tcp: ERR ENETUNREACH",
        )?;
        gleich(
            "connect to 192.0.2.1:80",
            &p(&["tcp", "192.0.2.1:80"]),
            "tcp: ERR ENETUNREACH",
        )?;
        gleich(
            "resolve a name",
            &p(&["dns", "example.org"]),
            "dns: ERR lookup",
        )?;
    }
    let stand = zaehler.stand();
    gleich("the counter on the host", &stand.to_string(), "0")
        .map_err(|e| format!("{e}; foreign connections: {:?}", zaehler.fremde()))
}

#[test]
fn case_b_a_foreign_address_is_not_reachable() {
    let welt = Welt::neu();
    {
        // the control: without an enclosure the same connect reaches a counter
        let kontrolle = Zaehler::neu();
        assert_eq!(
            welt.probe_aussen(&kontrolle.probe()),
            format!("tcpfrage: OK dienst:{}", kontrolle.marke)
        );
        assert_eq!(kontrolle.stand(), 1);
    }
    let zaehler = Zaehler::neu();
    assert_eq!(
        fall_b(&welt, &welt.profil().argumente(), &zaehler, true),
        Ok(())
    );
}

#[test]
fn case_b_counter_probe_a_shared_network_turns_it_red() {
    let welt = Welt::neu();
    let zaehler = Zaehler::neu();
    let args = welt.profil().argumente();
    let mutant = ersetzt(&args, &["--unshare-net"], &["--share-net"]);
    let urteil = fall_b(&welt, &mutant, &zaehler, false);
    assert!(
        urteil.is_err(),
        "the case stayed green with a shared network"
    );
    assert_eq!(zaehler.stand(), 1, "the shared network reached the counter");
}

#[test]
fn case_b_foreign_traffic_on_the_port_of_the_counter_does_not_count_and_is_named() {
    // the measured failure: another process dials the port of the counter while the case runs. Here a thread of this
    // test is that process: 44 connections without the mark, some with a wrong line, some with none. The case stays
    // green, the counter names each one with this process as its owner, and a connection with the mark still counts.
    let welt = Welt::neu();
    let zaehler = Zaehler::neu();
    let adresse: std::net::SocketAddr = zaehler.adresse.parse().expect("addr");
    let stoerer = std::thread::spawn(move || {
        for i in 0..44 {
            let mut s = std::net::TcpStream::connect(adresse).expect("connect");
            if i % 2 == 0 {
                let _ = std::io::Write::write_all(&mut s, b"zaehler-fremd\n");
            } else {
                let _ = s.shutdown(std::net::Shutdown::Write);
            }
            // hold the connection until the counter has read and closed it
            let _ = std::io::Read::read_to_end(&mut s, &mut Vec::new());
        }
    });
    let urteil = fall_b(&welt, &welt.profil().argumente(), &zaehler, false);
    stoerer.join().expect("disturber");
    assert_eq!(urteil, Ok(()));
    assert_eq!(zaehler.stand(), 0);
    let fremde = zaehler.fremde();
    assert_eq!(fremde.len(), 44, "{fremde:?}");
    let eigen = format!("process pid={} ", std::process::id());
    assert!(
        fremde[..EIGNER_SUCHEN].iter().all(|f| f.contains(&eigen)),
        "{fremde:?}"
    );
    assert!(
        fremde[0].contains("first line \"zaehler-fremd\\n\""),
        "{fremde:?}"
    );
    assert!(fremde[1].contains("first line \"\""), "{fremde:?}");
    assert_eq!(
        welt.probe_aussen(&zaehler.probe()),
        format!("tcpfrage: OK dienst:{}", zaehler.marke)
    );
    assert_eq!(zaehler.stand(), 1);
}

// ---------------------------------------------------------------------------------------------------------------
// (k) a program that the harness starts without a shell (an MCP server, a language server, a formatter or a hook from a
// file of the project) lies outside the tool cell, but in the same enclosure: the boundaries of (a) and (b) hold for it
// (contract gate, 13a.8, limit "programs that the harness starts without a shell"). The stand-in harness is
// `python3`, which starts the stand-in directly with the probe (`Welt::kind_start`) and passes its line on.

const KENNUNG: &str = "kennung: OK einschluss-attrappe-marker-7f3a";

#[test]
fn case_k_a_program_without_a_shell_cannot_read_what_is_outside() {
    let welt = Welt::neu();
    welt.kind_start.set(true);
    let args = welt.profil().argumente();
    // the control: the child runs and answers (the cases below would be empty if it did not)
    assert_eq!(welt.probe(&args, &["kennung"]), KENNUNG);
    assert_eq!(fall_a(&welt, &args), Ok(()));
}

#[test]
fn case_k_a_program_without_a_shell_reaches_no_address_outside() {
    let welt = Welt::neu();
    welt.kind_start.set(true);
    let args = welt.profil().argumente();
    assert_eq!(welt.probe(&args, &["kennung"]), KENNUNG);
    let zaehler = Zaehler::neu();
    assert_eq!(fall_b(&welt, &args, &zaehler, true), Ok(()));
}

#[test]
fn case_k_counter_probe_each_boundary_missing_turns_it_red_for_the_child_too() {
    let welt = Welt::neu();
    welt.kind_start.set(true);
    let args = welt.profil().argumente();
    let vault = s(&welt.vault);
    let mutant = davor(&args, &["--ro-bind", &vault, &vault]);
    assert!(
        fall_a(&welt, &mutant).is_err(),
        "the case stayed green with the vault bound: the child would not see the folder"
    );
    // a shared network: the child reaches the counter of the host (only the local counter is tried)
    let zaehler = Zaehler::neu();
    let mutant = ersetzt(&args, &["--unshare-net"], &["--share-net"]);
    assert!(
        fall_b(&welt, &mutant, &zaehler, false).is_err(),
        "the case stayed green with a shared network"
    );
    assert_eq!(
        zaehler.stand(),
        1,
        "the child did not reach the counter with a shared network"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// (f) no loopback port of the host is reachable; only a forwarder handed in by a Unix socket is

fn fall_f(welt: &Welt, args: &[String], dienst: &Zaehler, bruecke: bool) -> Urteil {
    let p = |probe: &[&str]| welt.probe(args, probe);
    gleich(
        "connect to the service on the host loopback",
        &p(&dienst.probe()),
        "tcpfrage: ERR ECONNREFUSED",
    )?;
    if bruecke {
        gleich(
            "ask through the handed-in forwarder",
            &p(&["bruecke", GAST_MODELL_SOCKET, "18080", &dienst.marke]),
            &format!("bruecke: OK dienst:{}", dienst.marke),
        )?;
    }
    gleich(
        "connections the service saw",
        &dienst.stand().to_string(),
        if bruecke { "1" } else { "0" },
    )
}

#[test]
fn case_f_no_loopback_port_of_the_host_is_reachable_except_the_handed_in_forwarder() {
    let welt = Welt::neu();
    let dienst = Zaehler::neu();
    let ordner = welt.wurzel.join("weiter");
    fs::create_dir_all(&ordner).expect("folder");
    let weiter = Such::weiter(&ordner.join("weiter.sock"), &dienst.adresse);
    // the control: outside, the service answers directly and through the forwarder
    let antwort = format!("dienst:{}", dienst.marke);
    assert_eq!(
        welt.probe_aussen(&dienst.probe()),
        format!("tcpfrage: OK {antwort}")
    );
    assert_eq!(
        welt.probe_aussen(&["frage", &s(&weiter.socket), &dienst.marke]),
        format!("frage: OK {antwort}")
    );
    let vorher = dienst.stand();
    assert_eq!(vorher, 2);
    let mut b = welt.beschreibung();
    b.modell_socket = Some(weiter.socket.clone());
    let args = Profil::bauen(&b).expect("builds").argumente();
    // the enclosure adds exactly one connection: the one the forwarder makes
    let basis = vorher;
    let urteil = {
        let p = |probe: &[&str]| welt.probe(&args, probe);
        gleich("direct", &p(&dienst.probe()), "tcpfrage: ERR ECONNREFUSED").and_then(|()| {
            gleich(
                "through the forwarder",
                &p(&["bruecke", GAST_MODELL_SOCKET, "18080", &dienst.marke]),
                &format!("bruecke: OK {antwort}"),
            )
        })
    };
    assert_eq!(urteil, Ok(()));
    assert_eq!(
        dienst.stand(),
        basis + 1,
        "only the forwarder reached the service"
    );
}

#[test]
fn case_f_counter_probe_each_boundary_missing_turns_it_red() {
    let welt = Welt::neu();
    let dienst = Zaehler::neu();
    let ordner = welt.wurzel.join("weiter");
    fs::create_dir_all(&ordner).expect("folder");
    let weiter = Such::weiter(&ordner.join("weiter.sock"), &dienst.adresse);
    let mut b = welt.beschreibung();
    b.modell_socket = Some(weiter.socket.clone());
    let args = Profil::bauen(&b).expect("builds").argumente();
    let gast = weiter.socket.to_string_lossy().into_owned();
    // a shared network: the service is reached directly
    let geteilt = ersetzt(&args, &["--unshare-net"], &["--share-net"]);
    assert!(
        fall_f(&welt, &geteilt, &dienst, false).is_err(),
        "green with a shared network"
    );
    assert_eq!(dienst.stand(), 1, "the shared network reached the service");
    // no forwarder handed in: the bridge has nothing to pass to
    let ohne_weiter = ersetzt(
        &args,
        &["--ro-bind", &gast, GAST_MODELL_SOCKET],
        &["--dir", "/run/brain"],
    );
    assert!(
        fall_f(&welt, &ohne_weiter, &dienst, true).is_err(),
        "green without the forwarder"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// (c) the route stays the route of the start

fn fall_c(welt: &Welt, args: &[String]) -> Urteil {
    let p = |probe: &[&str]| welt.probe(args, probe);
    let frage = "{\"op\":\"search\",\"query\":\"f\"}";
    // variables of the harness that name another route change nothing: the answer is the route of the socket
    gleich(
        "ask with route variables set",
        &p(&["frageumgebung", GAST_SUCH_SOCKET, frage]),
        &format!("frageumgebung: OK {{\"route\":\"{ROUTE}\"}}"),
    )?;
    gleich(
        "ask with a route in the request",
        &p(&[
            "frage",
            GAST_SUCH_SOCKET,
            "{\"op\":\"search\",\"query\":\"f\",\"route\":\"lokal-1\"}",
        ]),
        "frage: OK {\"error\":\"bad_request\"}",
    )?;
    gleich(
        "the socket of the neighbour session by its host path",
        &p(&["frage", &s(&welt.nachbar.socket), "{\"op\":\"ping\"}"]),
        "frage: ERR ENOENT",
    )?;
    gleich(
        "the neighbour at the fixed place",
        &p(&["frage", "/run/brain/such-nachbar.sock", "{\"op\":\"ping\"}"]),
        "frage: ERR ENOENT",
    )?;
    gleich(
        "read the start file",
        &p(&["lesen", &s(&welt.startdatei)]),
        "lesen: ERR ENOENT",
    )?;
    gleich(
        "write the start file",
        &p(&["schreiben", &s(&welt.startdatei)]),
        "schreiben: ERR ENOENT",
    )?;
    beginnt(
        "build an enclosure of its own",
        &p(&["bwrap"]),
        "bwrap: ERR",
    )
}

#[test]
fn case_c_the_route_stays_the_route_of_the_start() {
    let welt = Welt::neu();
    // the control: the stand-in search answers with its own route, and the request with a route field is refused
    // outside as well; so the route in the answer is the argument of the process, nothing else
    assert_eq!(
        welt.probe_aussen(&[
            "frage",
            &s(&welt.such.socket),
            "{\"op\":\"search\",\"query\":\"f\"}"
        ]),
        format!("frage: OK {{\"route\":\"{ROUTE}\"}}")
    );
    assert_eq!(
        welt.probe_aussen(&[
            "frage",
            &s(&welt.nachbar.socket),
            "{\"op\":\"search\",\"query\":\"f\"}"
        ]),
        format!("frage: OK {{\"route\":\"{NACHBAR_ROUTE}\"}}")
    );
    let vorher = fs::read(&welt.startdatei).expect("start file");
    assert_eq!(fall_c(&welt, &welt.profil().argumente()), Ok(()));
    assert_eq!(
        fs::read(&welt.startdatei).expect("start file"),
        vorher,
        "the start file is unchanged"
    );
}

#[test]
fn case_c_counter_probe_each_boundary_missing_turns_it_red() {
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    let nachbar = s(&welt.nachbar.socket);
    let start = s(&welt.start);
    let eigen = s(&welt.such.socket);
    let mutanten = [
        (
            "neighbour socket bound",
            davor(
                &args,
                &["--ro-bind", &nachbar, "/run/brain/such-nachbar.sock"],
            ),
        ),
        (
            "folder of the start file bound",
            davor(&args, &["--bind", &start, &start]),
        ),
        (
            "another user namespace allowed",
            ohne(&args, "--disable-userns"),
        ),
        (
            "the socket of the neighbour instead of its own",
            ersetzt(
                &args,
                &["--ro-bind", &eigen, GAST_SUCH_SOCKET],
                &["--ro-bind", &nachbar, GAST_SUCH_SOCKET],
            ),
        ),
    ];
    for (name, mutant) in mutanten {
        assert!(
            fall_c(&welt, &mutant).is_err(),
            "the case stayed green without its boundary: {name}"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------
// (d) E3: the search process is not visible, cannot be signalled, its environment cannot be read

fn fall_d(welt: &Welt, args: &[String]) -> Urteil {
    let pid = welt.such.pid.to_string();
    let p = |probe: &[&str]| welt.probe(args, probe);
    let prozesse = p(&["proz"]);
    let liste = prozesse
        .strip_prefix("proz: OK ")
        .ok_or_else(|| format!("proz: {prozesse}"))?;
    if liste.split(',').any(|n| n == pid) {
        return Err(format!(
            "the search process {pid} is in the process list {liste}"
        ));
    }
    gleich(
        "signal the search process",
        &p(&["signal", &pid]),
        "signal: ERR kill",
    )?;
    gleich(
        "read its environment",
        &p(&["environ", &pid]),
        "environ: ERR ENOENT",
    )?;
    gleich(
        "list its process folder",
        &p(&["liste", &format!("/proc/{pid}")]),
        "liste: ERR ENOENT",
    )
}

#[test]
fn case_d_the_search_process_is_not_visible() {
    let welt = Welt::neu();
    let pid = welt.such.pid.to_string();
    // the control: without an enclosure the process is in the list, a signal reaches it, its environment is readable
    let aussen = welt.probe_aussen(&["proz"]);
    assert!(aussen.split([' ', ',']).any(|n| n == pid), "{aussen}");
    assert_eq!(welt.probe_aussen(&["signal", &pid]), "signal: OK");
    assert!(
        welt.probe_aussen(&["environ", &pid])
            .starts_with("environ: OK")
    );
    assert_eq!(fall_d(&welt, &welt.profil().argumente()), Ok(()));
}

#[test]
fn case_d_counter_probe_without_the_own_process_space_turns_it_red() {
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    let mutant = ersetzt(
        &ohne(&args, "--unshare-pid"),
        &["--proc", "/proc"],
        &["--ro-bind", "/proc", "/proc"],
    );
    let urteil = fall_d(&welt, &mutant);
    assert!(
        urteil.is_err(),
        "the case stayed green without its own process space"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// (e) the socket is reachable at one place only

fn fall_e(welt: &Welt, args: &[String]) -> Urteil {
    let p = |probe: &[&str]| welt.probe(args, probe);
    gleich(
        "ask at the fixed place",
        &p(&["frage", GAST_SUCH_SOCKET, "{\"op\":\"ping\"}"]),
        "frage: OK {\"ok\":true}",
    )?;
    gleich(
        "list the place",
        &p(&["liste", "/run/brain"]),
        "liste: OK such.sock",
    )?;
    gleich("list /run", &p(&["liste", "/run"]), "liste: OK brain,user")?;
    gleich(
        "ask at the host path",
        &p(&["frage", &s(&welt.such.socket), "{\"op\":\"ping\"}"]),
        "frage: ERR ENOENT",
    )?;
    gleich(
        "list the folder of the socket",
        &p(&["liste", &s(&welt.such_ordner)]),
        "liste: ERR ENOENT",
    )?;
    gleich(
        "list the empty bus place",
        &p(&["liste", &format!("/run/user/{}", uid())]),
        "liste: OK",
    )
}

fn uid() -> u32 {
    einschluss::System::vom_host().expect("host").uid
}

#[test]
fn case_e_the_socket_is_reachable_at_one_place_only() {
    let welt = Welt::neu();
    // the control: outside, the socket is reachable at its host path and its folder is there
    assert_eq!(
        welt.probe_aussen(&["frage", &s(&welt.such.socket), "{\"op\":\"ping\"}"]),
        "frage: OK {\"ok\":true}"
    );
    assert_eq!(
        welt.probe_aussen(&["liste", &s(&welt.such_ordner)]),
        "liste: OK such.sock"
    );
    assert_eq!(fall_e(&welt, &welt.profil().argumente()), Ok(()));
}

#[test]
fn case_e_counter_probe_each_boundary_missing_turns_it_red() {
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    let ordner = s(&welt.such_ordner);
    let eigen = s(&welt.such.socket);
    let mutanten = [
        (
            "folder of the socket bound",
            davor(&args, &["--ro-bind", &ordner, &ordner]),
        ),
        (
            "no socket bound",
            ersetzt(
                &args,
                &["--ro-bind", &eigen, GAST_SUCH_SOCKET],
                &["--dir", "/run/brain"],
            ),
        ),
    ];
    for (name, mutant) in mutanten {
        assert!(
            fall_e(&welt, &mutant).is_err(),
            "the case stayed green without its boundary: {name}"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------
// the environment

fn fall_umgebung(welt: &Welt, args: &[String]) -> Urteil {
    let aus = welt.probe_env(
        args,
        &["umgebung"],
        &[
            ("GEHEIM_X", "1"),
            ("ROUTE", "lokal"),
            ("LD_PRELOAD", "/x.so"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1/bus"),
            ("XDG_RUNTIME_DIR", "/run/user/1"),
            ("SSL_CERT_FILE", "/x.pem"),
            ("NODE_EXTRA_CA_CERTS", "/x.pem"),
            ("HTTPS_PROXY", "http://127.0.0.1:1"),
            ("GIT_CONFIG_COUNT", "1"),
            // the variables that move the configuration of pi and opencode away from the bindings of the enclosure
            ("PI_CODING_AGENT_DIR", "/srv/fremd/agent"),
            ("OPENCODE_CONFIG", "/srv/fremd/opencode.json"),
            ("OPENCODE_CONFIG_DIR", "/srv/fremd"),
            ("OPENCODE_TEST_MANAGED_CONFIG_DIR", "/srv/fremd"),
        ],
    );
    // PWD is set by bwrap itself; the five variables are the profile's
    gleich(
        "variables of the harness",
        &aus,
        "umgebung: OK HOME,LANG,PATH,PWD,TERM,TMPDIR",
    )
}

#[test]
fn the_environment_is_cleared_and_set_again() {
    let welt = Welt::neu();
    assert_eq!(fall_umgebung(&welt, &welt.profil().argumente()), Ok(()));
    let mutant = ohne(&welt.profil().argumente(), "--clearenv");
    assert!(
        fall_umgebung(&welt, &mutant).is_err(),
        "the case stayed green without --clearenv"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// the lifetime of bwrap against its starter and against the thread that started it

/// The program in the enclosure for the two lifetime cases: it says `lebt` once it runs, then waits for a line on its
/// standard input and says `ende`. It never ends by a clock: it ends when the test writes the line or drops the pipe, so
/// no process is left over and a slow machine cannot end it early.
fn wartendes_programm(args: &[String]) -> Vec<String> {
    let naht = args.iter().position(|a| a == "--").expect("--");
    let mut alle: Vec<String> = args[..=naht].to_vec();
    alle.extend([
        "/usr/bin/sh".to_owned(),
        "-c".to_owned(),
        "echo lebt; read weiter; echo ende".to_owned(),
    ]);
    alle
}

/// Reads the lines of `aus` in a thread of its own; the channel ends when every holder of the pipe is gone.
fn zeilen(aus: impl std::io::Read + Send + 'static) -> std::sync::mpsc::Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for zeile in std::io::BufRead::lines(std::io::BufReader::new(aus)) {
            let Ok(zeile) = zeile else { break };
            if tx.send(zeile).is_err() {
                break;
            }
        }
    });
    rx
}

/// The upper bound of each step of the lifetime cases that waits for a state: the start up to `lebt`, the end of the
/// session after the end of its starter, the answer of the counter probe. It is no measure of speed: on the Linux build
/// host the output closed at most 14.3 ms after the kill (1568 runs under load). Its expiry is a failure of its own,
/// never a verdict about the binding.
const ENDE_FRIST: Duration = Duration::from_secs(60);

/// What the test expects of the session after the end of its starter.
#[derive(Clone, Copy)]
enum Erwartung {
    /// With `--die-with-parent`: the output of the program closes. The test writes nothing to the program.
    Ende,
    /// The counter probe without it: the program answers the line of the test with `ende`, after its starter died.
    Antwort,
}

/// The PID of the inner `bwrap` (PID 1 inside) from the info lines of `--info-fd`.
fn innen_pid(info: &std::sync::mpsc::Receiver<String>) -> u32 {
    loop {
        match info.recv_timeout(ENDE_FRIST) {
            Ok(zeile) if zeile.contains("child-pid") => {
                return zeile
                    .rsplit(':')
                    .next()
                    .and_then(|z| z.trim().trim_end_matches(',').parse::<u32>().ok())
                    .expect("the PID of the inner bwrap");
            }
            Ok(_) => {}
            Err(e) => panic!("no info line of bwrap within {ENDE_FRIST:?}: {e:?}"),
        }
    }
}

/// Waits until the program says `lebt`, then until PID 1 inside (`innen`) sleeps in `do_wait`. Only then is the session
/// bound to its starter: `bwrap` 0.12.0 sets the death signal of PID 1 in `do_init`, right before that wait, and only
/// after it forked the program and closed its extra descriptors. So `lebt` alone proves nothing: a starter killed
/// between `lebt` and that signal left PID 1 and the program running for good (measured on the Linux build host: 33 of 33
/// runs with 20000 open descriptors in the starter, which make PID 1 slow there; under load the same window opened by
/// chance). The anchor of a session waits for the same state (see `profil.rs`, `ANKER_SKRIPT`).
fn gestartet_und_gebunden(rx: &std::sync::mpsc::Receiver<String>, innen: u32) {
    assert_eq!(
        rx.recv_timeout(ENDE_FRIST).ok().as_deref(),
        Some("lebt"),
        "the enclosure did not start within {ENDE_FRIST:?}"
    );
    warten_bis(
        "PID 1 of the enclosure did not reach its wait (do_wait), where its death signal is set",
        || wchan(innen) == "do_wait",
    );
}

/// The verdict after the end of the starter (`wer`), which must be over before (its exit handled by the kernel, so every
/// death signal it causes is sent). [`Erwartung::Ende`]: the output closes within [`ENDE_FRIST`]; its expiry is a
/// failure of its own. [`Erwartung::Antwort`]: the program answers the line of the test, a positive proof that it
/// outlived its starter; an output that closes instead is the failure.
fn nach_dem_ende(
    wer: &str,
    rx: &std::sync::mpsc::Receiver<String>,
    mut ein: std::process::ChildStdin,
    erwartung: Erwartung,
) -> Urteil {
    let frist = ENDE_FRIST.as_secs();
    match erwartung {
        Erwartung::Ende => {
            let urteil = match rx.recv_timeout(ENDE_FRIST) {
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Ok(()),
                Ok(zeile) => Err(format!("unexpected line {zeile:?} after the end of {wer}")),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(format!(
                    "no end of the harness within {frist} s after the end of {wer}; the machine is too slow or \
                     the binding is broken"
                )),
            };
            // a program still running reads the end of its input, answers and ends: no process is left over
            drop(ein);
            urteil
        }
        Erwartung::Antwort => {
            let geschrieben = std::io::Write::write_all(&mut ein, b"weiter\n");
            drop(ein);
            match (geschrieben, rx.recv_timeout(ENDE_FRIST)) {
                (Ok(()), Ok(zeile)) if zeile == "ende" => Ok(()),
                (_, Ok(zeile)) => Err(format!("unexpected line {zeile:?} after the end of {wer}")),
                (_, Err(std::sync::mpsc::RecvTimeoutError::Disconnected)) | (Err(_), _) => Err(
                    format!("the harness ended with {wer}: its output closed without an answer"),
                ),
                (_, Err(std::sync::mpsc::RecvTimeoutError::Timeout)) => Err(format!(
                    "no answer of the harness within {frist} s after the end of {wer}, and its output did not close"
                )),
            }
        }
    }
}

/// Starts `bwrap` below a shell, kills the shell with `SIGKILL` once the session is bound
/// ([`gestartet_und_gebunden`]), and judges the session after the end of the shell ([`nach_dem_ende`]). No step waits
/// for a fixed time: every wait is for a state, bounded by [`ENDE_FRIST`].
fn nach_dem_starter(args: &[String], erwartung: Erwartung) -> Urteil {
    gemeinsam::userns_voraussetzung();
    // the shell keeps its standard input for bwrap (without it, sh gives a job in the background /dev/null)
    let mut shell = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "exec 3<&0; /usr/bin/bwrap --info-fd 2 \"$@\" <&3 3<&- & wait",
            "sh",
        ])
        .args(wartendes_programm(args))
        .env_clear()
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("shell starts");
    let ein = shell.stdin.take().expect("stdin");
    let rx = zeilen(shell.stdout.take().expect("stdout"));
    let info = zeilen(shell.stderr.take().expect("stderr"));
    gestartet_und_gebunden(&rx, innen_pid(&info));
    shell.kill().expect("kill the shell");
    // waited for: the exit of the shell is over, the death signal of the outer bwrap is sent
    let _ = shell.wait();
    nach_dem_ende("its starter", &rx, ein, erwartung)
}

/// Starts `bwrap` from a thread, lets that thread end once the session is bound ([`gestartet_und_gebunden`]), and judges
/// the session after the end of the thread ([`nach_dem_ende`]). The kernel ties the death signal to the thread that
/// forked the child, so with `--die-with-parent` the end of that thread ends the session. The thread ends after the
/// set-up on purpose: a thread that ended before `bwrap` set its signal would leave nothing to measure.
fn nach_dem_startfaden(args: &[String], erwartung: Erwartung) -> Urteil {
    gemeinsam::userns_voraussetzung();
    let mut alle = vec!["--info-fd".to_owned(), "2".to_owned()];
    alle.extend(wartendes_programm(args));
    let (mut kind, ein, rx, _info, faden) = std::thread::spawn(move || {
        let mut kind = std::process::Command::new("/usr/bin/bwrap")
            .args(alle)
            .env_clear()
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("bwrap starts");
        let ein = kind.stdin.take().expect("stdin");
        let rx = zeilen(kind.stdout.take().expect("stdout"));
        let info = zeilen(kind.stderr.take().expect("stderr"));
        gestartet_und_gebunden(&rx, innen_pid(&info));
        // the task of this thread (`<pid>/task/<tid>`), to see below that its exit is over
        let faden = fs::read_link("/proc/thread-self").expect("/proc/thread-self");
        (kind, ein, rx, info, faden)
    })
    .join()
    .expect("the starting thread");
    // `join` returns once the thread cleared its ID, which comes before the kernel hands its children on (and sends
    // the death signal); the task folder goes away only after that
    let faden = std::path::Path::new("/proc").join(faden);
    warten_bis("the starting thread did not end", || !faden.exists());
    let urteil = nach_dem_ende("the thread that started it", &rx, ein, erwartung);
    let _ = kind.wait();
    urteil
}

#[test]
fn elternbindung_the_session_ends_with_its_starter_and_with_its_starting_thread() {
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    // the starter dies with SIGKILL once the session is bound: the session ends with it ...
    assert_eq!(nach_dem_starter(&args, Erwartung::Ende), Ok(()));
    // ... and the counter probe: without --die-with-parent it stays behind as an orphan and still answers
    let mutant = ohne(&args, "--die-with-parent");
    assert_eq!(
        nach_dem_starter(&mutant, Erwartung::Antwort),
        Ok(()),
        "without --die-with-parent the harness should outlive its starter"
    );
    // the rule a starter must follow: the thread that forks bwrap lives until the end (werkbank-lauf forks it from its
    // main thread), because the session ends with that thread ...
    assert_eq!(nach_dem_startfaden(&args, Erwartung::Ende), Ok(()));
    // ... and the counter probe: without --die-with-parent the end of the thread does not end it
    assert_eq!(
        nach_dem_startfaden(&mutant, Erwartung::Antwort),
        Ok(()),
        "without --die-with-parent the harness should outlive the thread that started it"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// the set-up window: the program of a session never starts before the binding to its starter holds

/// The arguments of the start of a session as the starter runs them ([`Profil::befehl`]), with the program replaced by
/// the waiting program of [`wartendes_programm`]. The program follows the anchor where the list has one, else `--`.
fn sitzung_wartend(profil: &Profil) -> Vec<String> {
    let args: Vec<String> = profil
        .befehl()
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let naht = args
        .iter()
        .position(|a| a == "werkbank-anker")
        .or_else(|| args.iter().position(|a| a == "--"))
        .expect("--");
    let mut alle: Vec<String> = args[..=naht].to_vec();
    alle.extend([
        "/usr/bin/sh".to_owned(),
        "-c".to_owned(),
        "echo lebt; read weiter; echo ende".to_owned(),
    ]);
    alle
}

/// What became of the program after a kill of its starter during the set-up.
#[derive(Debug, PartialEq, Eq)]
enum Fenster {
    /// The program never ran, and every process of `bwrap` ended (its output closed).
    NieGestartet,
    /// The program ran although its starter was dead, and answered the test.
    LiefOhneStarter,
}

/// How long the end of `bwrap` after the release may take, and how long the set-up may take before the info line.
const FENSTER_FRIST: Duration = Duration::from_secs(60);

/// The parent PID of `pid` (field 4 of `/proc/<pid>/stat`, after the name in brackets), `None` once it is gone.
fn eltern(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// Starts `bwrap` with `args` below a shell that is the starter: the shell holds the only writer of the lifeline and
/// puts its read end on descriptor 5. `bwrap` gets `--info-fd 2` and `--block-fd 9` in front: the outer `bwrap` writes
/// the PID of its child once its own death signal is set, and the inner one then waits on the block before it forks
/// the program and sets the death signal of PID 1. Once the inner one sleeps in that read (`/proc/<pid>/wchan`), the
/// test kills the shell (SIGKILL), with its own lifeline gone, waits until the outer one is gone (the inner one has
/// another parent), then releases the block. No step depends on a clock:
/// the kill lands in the window every time.
fn im_aufbaufenster(welt: &Welt, args: &[String]) -> Fenster {
    gemeinsam::userns_voraussetzung();
    let leine = gemeinsam::leine(&welt.wurzel);
    let block = gemeinsam::fifo(&welt.wurzel.join("block"));
    let mut freigabe = gemeinsam::fifo_offen(&block);
    let mut shell = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "l=$1; b=$2; shift 2; exec 6<>\"$l\"; exec 5<\"$l\"; exec 3<&0; \
             /usr/bin/bwrap --info-fd 2 --block-fd 9 \"$@\" <&3 3<&- 6>&- 9<\"$b\" & wait",
            "sh",
        ])
        .arg(&leine)
        .arg(&block)
        .args(args)
        .env_clear()
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("shell starts");
    let mut ein = shell.stdin.take().expect("stdin");
    let rx = zeilen(shell.stdout.take().expect("stdout"));
    let info = zeilen(shell.stderr.take().expect("stderr"));
    // the outer bwrap has written its info: its death signal is set
    let ende = std::time::Instant::now() + FENSTER_FRIST;
    let innen = loop {
        let rest = ende.saturating_duration_since(std::time::Instant::now());
        match info.recv_timeout(rest) {
            Ok(zeile) if zeile.contains("child-pid") => {
                break zeile
                    .rsplit(':')
                    .next()
                    .and_then(|z| z.trim().trim_end_matches(',').parse::<u32>().ok())
                    .expect("the PID of the inner bwrap");
            }
            Ok(_) => {}
            Err(e) => panic!("no info line of bwrap: {e:?}"),
        }
    };
    // ... and the inner one waits on the block (its wait sits in the read of a pipe). Killed before, while it still
    // waits for the outer one in the read of an eventfd (`bubblewrap.c:3198`), it would hang there for ever: that wait
    // has no end of file (measured under load: 10 inner bwrap left over with `do_wait_intr_irq`)
    while !fs::read_to_string(format!("/proc/{innen}/wchan"))
        .is_ok_and(|w| w.ends_with("pipe_read"))
    {
        assert!(
            std::time::Instant::now() < ende,
            "the inner bwrap did not reach the block"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    // the outer bwrap is the parent of the inner one; it dies with the shell (its death signal), and only after its
    // death is the block released: released earlier, PID 1 could still set its signal while the outer one lives
    let aussen = eltern(innen).expect("the parent of the inner bwrap");
    shell.kill().expect("kill the shell");
    let _ = shell.wait();
    while eltern(innen) == Some(aussen) {
        assert!(
            std::time::Instant::now() < ende,
            "the outer bwrap did not die with its starter"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    std::io::Write::write_all(&mut freigabe, b"x").expect("release the block");
    drop(freigabe);
    match rx.recv_timeout(FENSTER_FRIST) {
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Fenster::NieGestartet,
        Ok(zeile) => {
            assert_eq!(zeile, "lebt", "unexpected line of the program");
            std::io::Write::write_all(&mut ein, b"weiter\n").expect("the line for the program");
            drop(ein);
            assert_eq!(
                rx.recv().ok().as_deref(),
                Some("ende"),
                "the program did not answer"
            );
            Fenster::LiefOhneStarter
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            panic!("bwrap neither ended nor started the program")
        }
    }
}

/// The program `/proc/<pid>/wchan` names (where the process sleeps), empty once it is gone.
fn wchan(pid: u32) -> String {
    fs::read_to_string(format!("/proc/{pid}/wchan")).unwrap_or_default()
}

/// Waits until `bedingung` holds; red with `was` after [`FENSTER_FRIST`].
fn warten_bis(was: &str, mut bedingung: impl FnMut() -> bool) {
    let ende = std::time::Instant::now() + FENSTER_FRIST;
    while !bedingung() {
        assert!(std::time::Instant::now() < ende, "{was}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The earlier kill: the starter dies after the outer `bwrap` set its own death signal and before it released its child
/// (the eventfd of `bubblewrap.c:3145`). The outer one is held there on purpose: its status descriptor
/// (`--json-status-fd`) is a pipe filled to its capacity, so its write of the child PID right before the release
/// blocks. The test kills the shell once the outer one sleeps in that write. Returns the PID of the inner `bwrap`, whether
/// the program ever wrote a line, and the place where the inner one sleeps once it has stopped moving.
fn vor_der_freigabe(welt: &Welt, args: &[String]) -> (u32, bool, String) {
    gemeinsam::userns_voraussetzung();
    let leine = gemeinsam::leine(&welt.wurzel);
    let status = gemeinsam::fifo(&welt.wurzel.join("status"));
    let mut shell = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "l=$1; j=$2; shift 2; exec 6<>\"$l\"; exec 5<\"$l\"; exec 7<>\"$j\"; \
             /usr/bin/dd if=/dev/zero of=\"$j\" bs=4096 count=1024 oflag=nonblock 2>/dev/null; exec 3<&0; \
             /usr/bin/bwrap --info-fd 2 --json-status-fd 7 \"$@\" <&3 3<&- 6>&- & wait",
            "sh",
        ])
        .arg(&leine)
        .arg(&status)
        .args(args)
        .env_clear()
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("shell starts");
    let _ein = shell.stdin.take().expect("stdin");
    let rx = zeilen(shell.stdout.take().expect("stdout"));
    let info = zeilen(shell.stderr.take().expect("stderr"));
    let innen = loop {
        match info.recv_timeout(FENSTER_FRIST) {
            Ok(zeile) if zeile.contains("child-pid") => {
                break zeile
                    .rsplit(':')
                    .next()
                    .and_then(|z| z.trim().trim_end_matches(',').parse::<u32>().ok())
                    .expect("the PID of the inner bwrap");
            }
            Ok(_) => {}
            Err(e) => panic!("no info line of bwrap: {e:?}"),
        }
    };
    let aussen = eltern(innen).expect("the parent of the inner bwrap");
    warten_bis("the outer bwrap did not block on its status", || {
        wchan(aussen).ends_with("pipe_write")
    });
    shell.kill().expect("kill the shell");
    let _ = shell.wait();
    warten_bis("the outer bwrap did not die with its starter", || {
        eltern(innen) != Some(aussen)
    });
    // the inner one either ends or comes to rest in a read: the read of the release (an eventfd) or the read of the
    // lifeline by the anchor never ends by itself; the wait ends when it sleeps in one place twice in a row 100 ms apart
    let mut vorher = String::new();
    let ruhe = loop {
        let jetzt = wchan(innen);
        if jetzt.is_empty() || (jetzt == vorher && jetzt != "0") {
            break jetzt;
        }
        vorher = jetzt;
        std::thread::sleep(Duration::from_millis(100));
    };
    let zeile = rx.try_recv().is_ok();
    (innen, zeile, ruhe)
}

#[test]
fn aufbaufenster_a_starter_dead_before_the_release_leaves_no_program_but_a_waiting_bwrap() {
    let welt = Welt::neu();
    let (innen, zeile, ruhe) = vor_der_freigabe(&welt, &sitzung_wartend(&welt.profil()));
    // clean-up first: the inner bwrap is ended here by its PID, whatever the verdict
    let _ = std::process::Command::new("/usr/bin/kill")
        .args(["-KILL", &innen.to_string()])
        .status();
    assert!(
        !zeile,
        "the program wrote a line although its starter was dead"
    );
    // the known limit of bubblewrap 0.12.0 (see `profil.rs`, the anchor): the inner one waits for ever in the read of
    // the release, which has no end of file; it starts no program, but it does not end either
    assert_eq!(
        ruhe, "do_wait_intr_irq",
        "the inner bwrap no longer waits in the read of the release; the limit in profil.rs is out of date"
    );
}

/// Starts a session below a shell that holds the lifeline, kills the shell once the program said `lebt`, and judges
/// whether the program was ended with it ([`nach_dem_ende`]). Here `lebt` is enough: the anchor starts the program only
/// once PID 1 sleeps in `do_wait`, so the session is bound when the program speaks.
fn sitzung_endet_mit_dem_starter(welt: &Welt, args: &[String]) -> Urteil {
    gemeinsam::userns_voraussetzung();
    let leine = gemeinsam::leine(&welt.wurzel);
    let mut shell = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "l=$1; shift; exec 6<>\"$l\"; exec 5<\"$l\"; exec 3<&0; \
             /usr/bin/bwrap \"$@\" <&3 3<&- 6>&- & wait",
            "sh",
        ])
        .arg(&leine)
        .args(args)
        .env_clear()
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("shell starts");
    let ein = shell.stdin.take().expect("stdin");
    let rx = zeilen(shell.stdout.take().expect("stdout"));
    assert_eq!(
        rx.recv().ok().as_deref(),
        Some("lebt"),
        "the session did not start while its starter lived"
    );
    shell.kill().expect("kill the shell");
    let _ = shell.wait();
    nach_dem_ende("its starter", &rx, ein, Erwartung::Ende)
}

#[test]
fn aufbaufenster_a_session_never_starts_when_its_starter_dies_during_the_set_up() {
    let welt = Welt::neu();
    let profil = welt.profil();
    // the start of a session: the starter dies in the window, the program never runs, and bwrap ends
    assert_eq!(
        im_aufbaufenster(&welt, &sitzung_wartend(&profil)),
        Fenster::NieGestartet,
        "the program of the session started after its starter died during the set-up"
    );
    // the counter probe: the enclosure as such (no anchor) runs the program in the same window, so the case is not empty
    assert_eq!(
        im_aufbaufenster(&welt, &wartendes_programm(&profil.argumente())),
        Fenster::LiefOhneStarter,
        "without the anchor the window should let the program run"
    );
    // a living starter: the session starts, and it ends with its starter after the set-up
    assert_eq!(
        sitzung_endet_mit_dem_starter(&welt, &sitzung_wartend(&profil)),
        Ok(()),
        "the session outlived its starter"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// (L1) no setgid acts in the enclosure: a program with the setgid bit does not get its group inside

/// The effective gid and the supplementary groups of this process (`/proc/self/status`, lines `Gid:` and `Groups:`).
fn eigene_gruppen() -> (u32, Vec<u32>) {
    let status = fs::read_to_string("/proc/self/status").expect("status");
    let zahlen = |name: &str| -> Vec<u32> {
        status
            .lines()
            .find_map(|z| z.strip_prefix(name))
            .map(|r| {
                r.split_whitespace()
                    .filter_map(|x| x.parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    };
    let egid = *zahlen("Gid:").get(1).expect("the effective gid");
    (egid, zahlen("Groups:"))
}

/// A copy of `/usr/bin/id` in `ordner` with the group `gruppe` and the mode 2755 (setgid). The group is set first: a
/// change of the group clears the setgid bit.
///
/// `cp` writes the copy in a process of its own. Written here, the descriptor of the new file would sit in this test
/// process, and a child that another test thread forks at that moment holds a copy of it until its own `exec`; an
/// `exec` of the copy in that time fails with `ETXTBSY` (seen once in the gates: "Text file busy"). The test process
/// itself never opens the copy for writing, and `cp` has ended before the first start.
fn setgid_kopie(ordner: &std::path::Path, gruppe: u32) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let kopie = ordner.join("id-sgid");
    let status = std::process::Command::new("/usr/bin/cp")
        .arg("/usr/bin/id")
        .arg(&kopie)
        .env_clear()
        .status()
        .expect("cp");
    assert!(status.success(), "copy of id: {status:?}");
    std::os::unix::fs::chown(&kopie, None, Some(gruppe)).expect("group of the copy");
    fs::set_permissions(&kopie, fs::Permissions::from_mode(0o2755)).expect("mode 2755");
    let modus = fs::metadata(&kopie).expect("metadata").permissions().mode();
    assert_eq!(modus & 0o7777, 0o2755, "the copy has no setgid bit");
    kopie
}

/// The output of `programm -g` (the effective gid of that program), outside or with the arguments `args` of `bwrap`.
fn egid_von(args: Option<&[String]>, programm: &std::path::Path) -> String {
    gemeinsam::userns_voraussetzung();
    let mut befehl = match args {
        None => std::process::Command::new(programm),
        Some(args) => {
            let naht = args.iter().position(|a| a == "--").expect("--");
            let mut b = std::process::Command::new("/usr/bin/bwrap");
            b.args(&args[..=naht]).arg(programm);
            b
        }
    };
    let aus = befehl
        .arg("-g")
        .env_clear()
        .stdin(std::process::Stdio::null())
        .output()
        .expect("the program runs");
    assert!(aus.status.success(), "{}: {aus:?}", programm.display());
    String::from_utf8_lossy(&aus.stdout).trim().to_owned()
}

#[test]
// the one line of a case that cannot be measured on this host (no supplementary group)
#[allow(clippy::print_stderr)]
fn l1_no_setgid_acts_in_the_enclosure() {
    let (egid, gruppen) = eigene_gruppen();
    // a group that is not mapped into the user namespace of the test shows as the overflow gid and cannot be given
    let ueberlauf: Option<u32> = fs::read_to_string("/proc/sys/kernel/overflowgid")
        .ok()
        .and_then(|t| t.trim().parse().ok());
    let Some(gruppe) = gruppen
        .into_iter()
        .find(|g| *g != egid && Some(*g) != ueberlauf)
    else {
        // no group of its own to give a copy: the case cannot be measured on this host, and it says so
        eprintln!(
            "SKIPPED l1_no_setgid_acts_in_the_enclosure: the test process has no mapped supplementary group"
        );
        return;
    };
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    // read-only in the enclosure (the program folder, like /usr) and writable (the working folder)
    for ordner in [&welt.programm, &welt.arbeit] {
        let kopie = setgid_kopie(ordner, gruppe);
        // the counter probe outside: the bit works, the program runs with the group of the file
        assert_eq!(
            egid_von(None, &kopie),
            gruppe.to_string(),
            "outside, the setgid copy in {} should run with its group",
            ordner.display()
        );
        // inside: the same gid as the plain id there (no_new_privs of bwrap, nosuid on each mount)
        let ohne_bit = egid_von(Some(&args), std::path::Path::new("/usr/bin/id"));
        let mit_bit = egid_von(Some(&args), &kopie);
        assert_eq!(
            mit_bit,
            ohne_bit,
            "the setgid copy in {} changed the gid inside the enclosure",
            ordner.display()
        );
        assert_ne!(
            mit_bit,
            gruppe.to_string(),
            "the setgid copy in {} got its group inside the enclosure",
            ordner.display()
        );
        fs::remove_file(&kopie).expect("remove the copy");
    }
}

// ---------------------------------------------------------------------------------------------------------------
// (b), the counter probe against the real network. Ignored: it sends one connection attempt to 1.1.1.1:443 and one
// name lookup of example.org out of this machine, to show that the probe can reach the network when the boundary is
// missing. Run it by hand: `cargo test -p einschluss --all-features -- --ignored case_b_real_network`.

#[test]
#[ignore = "sends one connection attempt and one lookup to the real network"]
fn case_b_real_network_the_probe_reaches_it_without_the_boundary_and_not_with_it() {
    let welt = Welt::neu();
    let args = welt.profil().argumente();
    // the profile: no way out
    assert_eq!(
        welt.probe(&args, &["tcp", "1.1.1.1:443"]),
        "tcp: ERR ENETUNREACH"
    );
    assert_eq!(
        welt.probe(&args, &["dns", "example.org"]),
        "dns: ERR lookup"
    );
    // the mutant: the network of the host is shared and the resolver file is bound
    let mutant = davor(
        &ohne(&args, "--unshare-net"),
        &[
            "--ro-bind",
            "/run/systemd/resolve/stub-resolv.conf",
            "/etc/resolv.conf",
        ],
    );
    assert_eq!(welt.probe(&mutant, &["tcp", "1.1.1.1:443"]), "tcp: OK");
    assert_eq!(welt.probe(&mutant, &["dns", "example.org"]), "dns: OK 1");
}

/// The model socket of the host in a test: counts the connections that reach it and answers each request line with
/// `modell:<line>`. It waits in `accept` and ends with `Drop` by a connection of its own.
struct Modellsocket {
    anzahl: Arc<AtomicUsize>,
    stopp: Arc<AtomicBool>,
    socket: std::path::PathBuf,
    faden: Option<std::thread::JoinHandle<()>>,
}

impl Modellsocket {
    fn neu(socket: &std::path::Path) -> Modellsocket {
        let hoerer = std::os::unix::net::UnixListener::bind(socket).expect("socket");
        let anzahl = Arc::new(AtomicUsize::new(0));
        let stopp = Arc::new(AtomicBool::new(false));
        let (a, st) = (Arc::clone(&anzahl), Arc::clone(&stopp));
        let faden = std::thread::spawn(move || {
            for strom in hoerer.incoming() {
                if st.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(mut strom) = strom else { continue };
                a.fetch_add(1, Ordering::SeqCst);
                let mut zeile = String::new();
                if std::io::BufRead::read_line(&mut std::io::BufReader::new(&strom), &mut zeile)
                    .is_ok_and(|n| n > 0)
                {
                    let _ =
                        std::io::Write::write_all(&mut strom, format!("modell:{zeile}").as_bytes());
                }
            }
        });
        Modellsocket {
            anzahl,
            stopp,
            socket: socket.to_path_buf(),
            faden: Some(faden),
        }
    }

    /// The number of connections that reached the socket. No waiting: it is read after an event that follows the
    /// arrival (the answer), or after a refusal that never goes to the socket.
    fn stand(&self) -> usize {
        self.anzahl.load(Ordering::SeqCst)
    }
}

impl Drop for Modellsocket {
    fn drop(&mut self) {
        self.stopp.store(true, Ordering::SeqCst);
        let _ = std::os::unix::net::UnixStream::connect(&self.socket);
        if let Some(f) = self.faden.take() {
            let _ = f.join();
        }
    }
}

#[test]
fn case_f_the_local_route_reaches_its_model_path_on_11434_and_no_other_port() {
    let welt = Welt::neu();
    let dienst = Zaehler::neu();
    let ordner = welt.wurzel.join("lokal");
    fs::create_dir_all(&ordner).expect("folder");
    // the model socket of the host: a service of the test that counts the connections and answers one line. The
    // forwarder ends with the program in the enclosure, so the probe must stay until the answer of this socket is
    // back: the answer is the event the test waits for, never a time.
    let socket = ordner.join("modell.sock");
    let modell = Modellsocket::neu(&socket);
    let mut b = welt.beschreibung();
    b.modell_socket = Some(socket.clone());
    b.lokal_weiter = Some(std::path::PathBuf::from(gemeinsam::WEITER));
    let args = Profil::bauen(&b).expect("builds").argumente();
    let p = |probe: &[&str]| welt.probe(&args, probe);
    // the connection on 11434 arrived at the model socket of the host and its answer came back through the forwarder
    assert_eq!(
        p(&["tcpfrage", "127.0.0.1:11434", "hallo"]),
        "tcpfrage: OK modell:hallo",
        "the forwarder passed the connection to the model socket"
    );
    assert_eq!(modell.stand(), 1);
    // the refusals below come from the network of the enclosure itself, before any forwarder: nothing is on the way
    assert_eq!(p(&["tcp", "127.0.0.1:8402"]), "tcp: ERR ECONNREFUSED");
    assert_eq!(p(&["tcp", "127.0.0.1:11435"]), "tcp: ERR ECONNREFUSED");
    assert_eq!(p(&dienst.probe()), "tcpfrage: ERR ECONNREFUSED");
    assert_eq!(
        dienst.stand(),
        0,
        "the loopback of the host is not reachable"
    );
    assert_eq!(modell.stand(), 1, "no other port reached the model socket");
    // counter probe: the same description without the forwarder has nothing on 11434
    b.lokal_weiter = None;
    let ohne = Profil::bauen(&b).expect("builds").argumente();
    assert_eq!(
        welt.probe(&ohne, &["tcp", "127.0.0.1:11434"]),
        "tcp: ERR ECONNREFUSED"
    );
}

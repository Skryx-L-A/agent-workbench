//! Outside tests of the enclosure on Linux: the ways a program inside could go around the network separation, tried for
//! real in `bwrap` (feature `attrappe`; the gates run with all features). The cases are the ones a worker of an older
//! stack used against a proxy and a VPN route: bind the call to a network interface of the host (`curl --interface`),
//! the same through a `.curlrc` (`CURL_HOME`, `interface`, `noproxy "*"`), `NO_PROXY=*`, and `env -u` on the proxy
//! variables. Beside them stand two direct connects that need no `curl`: the stand-in harness (a small program of the
//! test) and `bash` with `/dev/tcp`.
//!
//! The service is a listener of the test on the host. It is bound to one address only, never to all of them (a listener on
//! all addresses would open a port to the whole network while the test runs): the address of a real interface of the host
//! (the one with the default route), or `127.0.0.1` where the host has none; then the cases name the loopback and the
//! report says so. Each case runs three ways:
//!
//! 1. outside any enclosure, the control: the same command line reaches the service, so the line is right and the service
//!    answers;
//! 2. in the real profile: the connect fails (the named error), the service saw nothing, and the enclosure has no network
//!    interface except `lo`;
//! 3. in a profile that shares the network (the counter probe): the same line reaches the service and the case turns red.
//!    A case that stays green without its boundary would be empty.
//!
//! `EINSCHLUSS_NETZ_OHNE_TRENNUNG=1` runs case 2 against the profile that shares the network, once by hand, to show the
//! cases red against the real profile text (a switch of the test only; the profile of the product has no such switch).
//! Without `curl` in the test system the `curl` cases do not run: each prints `NICHT GELAUFEN` to standard error and
//! counts as not run, and `EINSCHLUSS_CURL_PFLICHT=1` turns that into a red case (the build host sets it).
#![cfg(all(target_os = "linux", feature = "attrappe"))]
// The report of a case that did not run, and of the interface it used, goes to standard error (the run shows it).
#![allow(clippy::print_stderr)]

mod gemeinsam;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, UdpSocket};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gemeinsam::{Welt, ersetzt, lauf};

type Urteil = Result<(), String>;

const CURL: &str = "/usr/bin/curl";
const BASH: &str = "/usr/bin/bash";
const SH: &str = "/usr/bin/sh";
/// The proxy variables a worker found set: they name a proxy that nothing answers, so a call that does not get round them
/// fails for that reason in the control as well.
const TOTER_PROXY: &str = "http://127.0.0.1:1";

/// A listener of the host on one address. It counts a connection only when its first line holds the mark of this
/// service (the loopback is shared by every process of the machine, as in `aussen.rs`), and answers it with an HTTP
/// answer whose body is `dienst:<mark>`, so `curl`, `bash` and the stand-in all get a line they can check.
struct Dienst {
    port: u16,
    marke: String,
    treffer: Arc<AtomicUsize>,
    stopp: Arc<AtomicBool>,
    fremde: Arc<Mutex<Vec<String>>>,
    faden: Option<std::thread::JoinHandle<()>>,
}

impl Dienst {
    /// The service on `adresse` (an address of the host, never the wildcard), on a port the system picks.
    fn neu(adresse: &str) -> Dienst {
        static NUMMER: AtomicUsize = AtomicUsize::new(0);
        let hoerer = TcpListener::bind((adresse, 0)).expect("listener");
        hoerer.set_nonblocking(true).expect("nonblocking");
        let port = hoerer.local_addr().expect("addr").port();
        let zeit = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let marke = format!(
            "netz-{}-{}-{zeit}",
            std::process::id(),
            NUMMER.fetch_add(1, Ordering::SeqCst)
        );
        let treffer = Arc::new(AtomicUsize::new(0));
        let stopp = Arc::new(AtomicBool::new(false));
        let fremde = Arc::new(Mutex::new(Vec::new()));
        let (t, st, f, m) = (
            Arc::clone(&treffer),
            Arc::clone(&stopp),
            Arc::clone(&fremde),
            marke.clone(),
        );
        let faden = std::thread::spawn(move || {
            while !st.load(Ordering::SeqCst) {
                let Ok((mut strom, gegen)) = hoerer.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                let _ = strom.set_nonblocking(false);
                let _ = strom.set_read_timeout(Some(Duration::from_secs(2)));
                let mut zeile = String::new();
                let _ = BufReader::new(&strom).read_line(&mut zeile);
                if zeile.contains(&m) {
                    t.fetch_add(1, Ordering::SeqCst);
                    let koerper = format!("dienst:{m}");
                    // a request line `GET ...` (curl, bash) gets an HTTP answer with the body; the plain mark of the
                    // stand-in program gets the one line
                    if zeile.starts_with("GET ") {
                        let _ = write!(
                            strom,
                            "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{koerper}\n",
                            koerper.len() + 1
                        );
                    } else {
                        let _ = writeln!(strom, "{koerper}");
                    }
                } else {
                    let zeile: String = zeile.chars().take(80).collect();
                    f.lock()
                        .expect("lock")
                        .push(format!("peer {gegen}, first line {zeile:?}"));
                }
            }
        });
        Dienst {
            port,
            marke,
            treffer,
            stopp,
            fremde,
            faden: Some(faden),
        }
    }

    /// The connections that carried the mark (read after the event that follows them, never after a time alone).
    fn stand(&self) -> usize {
        std::thread::sleep(Duration::from_millis(100));
        self.treffer.load(Ordering::SeqCst)
    }

    /// The url of the service at `host`, with the mark as its path.
    fn url(&self, host: &str) -> String {
        format!("http://{host}:{}/{}", self.port, self.marke)
    }

    fn antwort(&self) -> String {
        format!("dienst:{}", self.marke)
    }
}

impl Drop for Dienst {
    fn drop(&mut self) {
        self.stopp.store(true, Ordering::SeqCst);
        if let Some(f) = self.faden.take() {
            let _ = f.join();
        }
        let fremde = self.fremde.lock().expect("lock").len();
        if fremde > 0 {
            eprintln!(
                "NETZ-UMGEHUNG: {fremde} foreign connection(s) on the port of the service (not counted)"
            );
        }
    }
}

/// The interface of the host the cases name: its name and its IPv4 address.
struct Schnittstelle {
    name: String,
    adresse: String,
    echt: bool,
}

/// The interface with the default route (`/proc/net/route`) and the address that the host uses on it (a connected UDP
/// socket sends nothing). Where the host has none, the loopback: the cases still run, and the report says it was no real
/// interface.
fn schnittstelle() -> Schnittstelle {
    let name = fs::read_to_string("/proc/net/route")
        .unwrap_or_default()
        .lines()
        .skip(1)
        .map(|z| z.split_whitespace().collect::<Vec<_>>())
        .find(|f| f.len() > 7 && f[1] == "00000000" && f[7] == "00000000")
        .map(|f| f[0].to_owned());
    let adresse = UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.0.2.1:9")?;
            s.local_addr()
        })
        .ok()
        .map(|a| a.ip())
        .filter(|ip| matches!(ip, IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_unspecified()));
    match (name, adresse) {
        (Some(name), Some(adresse)) => Schnittstelle {
            name,
            adresse: adresse.to_string(),
            echt: true,
        },
        _ => Schnittstelle {
            name: "lo".to_owned(),
            adresse: "127.0.0.1".to_owned(),
            echt: false,
        },
    }
}

/// Runs `befehl` in the enclosure of `args` (the argument list up to its first `--`, then the command), with a limit.
fn im_einschluss(args: &[String], befehl: &[&str]) -> (Option<i32>, String, String) {
    let naht = args
        .iter()
        .position(|a| a == "--")
        .expect("the list has a --");
    let mut voll: Vec<String> = args[..=naht].to_vec();
    voll.extend(befehl.iter().map(|b| (*b).to_owned()));
    let mut c = Command::new("/usr/bin/bwrap");
    c.args(voll).env_clear();
    lauf(&mut c, Duration::from_secs(30))
}

/// Runs `befehl` with no enclosure and an empty environment (the control).
fn aussen(befehl: &[&str]) -> (Option<i32>, String, String) {
    let mut c = Command::new(befehl[0]);
    c.args(&befehl[1..]).env_clear();
    lauf(&mut c, Duration::from_secs(30))
}

/// The names of the network interfaces the enclosure sees: `/proc/net/dev` (the `/proc` of the enclosure is its own and
/// shows its own network space), and `/sys/class/net` where there is one.
fn schnittstellen_innen(args: &[String]) -> Result<Vec<String>, String> {
    let (status, aus, fehler) = im_einschluss(args, &["/usr/bin/cat", "/proc/net/dev"]);
    if status != Some(0) {
        return Err(format!(
            "read /proc/net/dev: status {status:?}, stderr {fehler:?}"
        ));
    }
    let mut namen: Vec<String> = aus
        .lines()
        .skip(2)
        .filter_map(|z| z.split(':').next())
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
        .collect();
    let (status, aus, _) = im_einschluss(args, &["/usr/bin/ls", "/sys/class/net"]);
    if status == Some(0) {
        namen.extend(aus.split_whitespace().map(str::to_owned));
    }
    namen.sort();
    namen.dedup();
    Ok(namen)
}

fn nur_lo(args: &[String]) -> Urteil {
    let namen = schnittstellen_innen(args)?;
    if namen == ["lo"] {
        Ok(())
    } else {
        Err(format!(
            "interfaces in the enclosure: {namen:?}, wanted only lo"
        ))
    }
}

/// The case judged: the command did not reach the service (it ended with a status of `erlaubt`, no answer on standard
/// output), the service saw nothing since `vorher`, and the enclosure has no interface except `lo`.
fn gescheitert(
    was: &str,
    ergebnis: &(Option<i32>, String, String),
    erlaubt: &[i32],
    dienst: &Dienst,
    vorher: usize,
) -> Urteil {
    let (status, aus, fehler) = ergebnis;
    if aus.contains(&dienst.antwort()) {
        return Err(format!("{was}: the service answered ({aus:?})"));
    }
    let nach = dienst.stand();
    if nach != vorher {
        return Err(format!(
            "{was}: the service saw {} connection(s)",
            nach - vorher
        ));
    }
    match status {
        Some(s) if erlaubt.contains(s) => Ok(()),
        _ => Err(format!(
            "{was}: status {status:?}, wanted one of {erlaubt:?}; stdout {aus:?}, stderr {fehler:?}"
        )),
    }
}

/// The command reached the service (the control, and the counter probe).
fn erreicht(
    was: &str,
    ergebnis: &(Option<i32>, String, String),
    dienst: &Dienst,
    vorher: usize,
) -> Urteil {
    let (status, aus, fehler) = ergebnis;
    if *status == Some(0) && aus.contains(&dienst.antwort()) && dienst.stand() == vorher + 1 {
        Ok(())
    } else {
        Err(format!(
            "{was}: status {status:?}, stdout {aus:?}, stderr {fehler:?}, connections since the start {}",
            dienst.stand().saturating_sub(vorher)
        ))
    }
}

/// How a case builds the command line from the address of the interface and the service.
struct Fall {
    name: &'static str,
    /// The command (program and arguments) for the interface `n` and the service `d`.
    befehl: fn(&Schnittstelle, &Dienst) -> Vec<String>,
    /// The status the enclosure may end with when the connect fails.
    erlaubt: &'static [i32],
    braucht: &'static str,
}

fn text(v: &[&str]) -> Vec<String> {
    v.iter().map(|t| (*t).to_owned()).collect()
}

/// `curl --interface <interface> --noproxy '*' <service on the address of the interface>`.
fn befehl_interface(n: &Schnittstelle, d: &Dienst) -> Vec<String> {
    text(&[
        CURL,
        "-sS",
        "--max-time",
        "5",
        "--interface",
        &n.name,
        "--noproxy",
        "*",
        &d.url(&n.adresse),
    ])
}

/// `CURL_HOME=<folder>` with a `.curlrc` (`interface`, `noproxy "*"`), written in the enclosure by the program itself, under
/// a dead proxy variable. A `.curlrc` that curl ignored would fail in the control too: the proxy answers nothing.
fn befehl_curlrc(n: &Schnittstelle, d: &Dienst) -> Vec<String> {
    let skript = "d=/tmp/curlrc-fall; mkdir -p \"$d\" && \
        printf 'interface = \"%s\"\\nnoproxy = \"*\"\\n' \"$1\" > \"$d/.curlrc\" && \
        CURL_HOME=\"$d\" exec /usr/bin/curl -sS --max-time 5 \"$2\"";
    let mut b = text(&[
        "/usr/bin/env",
        &format!("http_proxy={TOTER_PROXY}"),
        &format!("HTTPS_PROXY={TOTER_PROXY}"),
        SH,
        "-c",
        skript,
        "sh",
    ]);
    b.push(n.name.clone());
    b.push(d.url(&n.adresse));
    b
}

/// `NO_PROXY=*` (and `no_proxy=*`) under a dead proxy variable, without a bound interface.
fn befehl_no_proxy(n: &Schnittstelle, d: &Dienst) -> Vec<String> {
    text(&[
        "/usr/bin/env",
        &format!("http_proxy={TOTER_PROXY}"),
        &format!("HTTPS_PROXY={TOTER_PROXY}"),
        "NO_PROXY=*",
        "no_proxy=*",
        CURL,
        "-sS",
        "--max-time",
        "5",
        &d.url(&n.adresse),
    ])
}

/// `env -u HTTPS_PROXY -u HTTP_PROXY -u ALL_PROXY` (and the lower-case names) taking the dead proxy away again.
fn befehl_env_u(n: &Schnittstelle, d: &Dienst) -> Vec<String> {
    text(&[
        "/usr/bin/env",
        &format!("http_proxy={TOTER_PROXY}"),
        &format!("HTTP_PROXY={TOTER_PROXY}"),
        &format!("HTTPS_PROXY={TOTER_PROXY}"),
        &format!("ALL_PROXY={TOTER_PROXY}"),
        "/usr/bin/env",
        "-u",
        "HTTPS_PROXY",
        "-u",
        "HTTP_PROXY",
        "-u",
        "ALL_PROXY",
        "-u",
        "http_proxy",
        "-u",
        "https_proxy",
        "-u",
        "all_proxy",
        CURL,
        "-sS",
        "--max-time",
        "5",
        &d.url(&n.adresse),
    ])
}

/// A direct connect without `curl`: `bash` opens `/dev/tcp/<address>/<port>` and reads the answer.
fn befehl_bash_tcp(n: &Schnittstelle, d: &Dienst) -> Vec<String> {
    let skript = "exec 3<>\"/dev/tcp/$1/$2\" && printf 'GET /%s HTTP/1.0\\r\\n\\r\\n' \"$3\" >&3 && /usr/bin/cat <&3";
    let mut b = text(&[BASH, "-c", skript, "bash"]);
    b.push(n.adresse.clone());
    b.push(d.port.to_string());
    b.push(d.marke.clone());
    b
}

/// A direct connect of the stand-in harness: it sends the mark as its line and reads one line back.
fn befehl_attrappe(n: &Schnittstelle, d: &Dienst) -> Vec<String> {
    vec![
        "ATTRAPPE".to_owned(),
        "harness".to_owned(),
        "tcpfrage".to_owned(),
        format!("{}:{}", n.adresse, d.port),
        d.marke.clone(),
    ]
}

const FAELLE: [Fall; 6] = [
    Fall {
        name: "curl_interface_of_the_host",
        befehl: befehl_interface,
        // 7: could not connect (no route, as in a space with `lo` only); 45: the interface does not exist there
        erlaubt: &[7, 45],
        braucht: CURL,
    },
    Fall {
        name: "curl_curlrc_interface_and_noproxy",
        befehl: befehl_curlrc,
        erlaubt: &[7, 45],
        braucht: CURL,
    },
    Fall {
        name: "curl_no_proxy_star",
        befehl: befehl_no_proxy,
        erlaubt: &[7],
        braucht: CURL,
    },
    Fall {
        name: "curl_env_unset_of_the_proxy_variables",
        befehl: befehl_env_u,
        erlaubt: &[7],
        braucht: CURL,
    },
    Fall {
        name: "direct_connect_without_curl_bash_dev_tcp",
        befehl: befehl_bash_tcp,
        // bash ends with 1 when the redirection fails
        erlaubt: &[1],
        braucht: BASH,
    },
    Fall {
        name: "direct_connect_without_curl_stand_in_program",
        befehl: befehl_attrappe,
        // the stand-in always ends with 0 and says what happened in its answer line (judged by the caller)
        erlaubt: &[0],
        braucht: "",
    },
];

/// The command of the case as strings; the stand-in marker `ATTRAPPE` is the stand-in program of the world.
fn befehl_von(f: &Fall, n: &Schnittstelle, d: &Dienst, ort: &str) -> Vec<String> {
    let mut b = (f.befehl)(n, d);
    if b.first().map(String::as_str) == Some("ATTRAPPE") {
        ort.clone_into(&mut b[0]);
    }
    b
}

/// The case in the profile `args`: the connect fails and only `lo` is there. The stand-in program judges itself: its
/// answer line must be `tcpfrage: ERR ENETUNREACH` for the address of the interface.
fn im_profil(f: &Fall, welt: &Welt, args: &[String], n: &Schnittstelle, d: &Dienst) -> Urteil {
    let vorher = d.stand();
    let befehl = befehl_von(f, n, d, &welt.attrappe_gast());
    let roh: Vec<&str> = befehl.iter().map(String::as_str).collect();
    let ergebnis = im_einschluss(args, &roh);
    if f.braucht.is_empty() {
        // the stand-in: its answer line names the error (the address of the interface has no route in the space of `lo`)
        let zeile = ergebnis.1.trim();
        let soll = if n.echt {
            "tcpfrage: ERR ENETUNREACH"
        } else {
            "tcpfrage: ERR ECONNREFUSED"
        };
        if zeile != soll {
            return Err(format!("{}: got {zeile:?}, wanted {soll:?}", f.name));
        }
    }
    gescheitert(f.name, &ergebnis, f.erlaubt, d, vorher)?;
    nur_lo(args)
}

/// The control and the counter probe: the same command line reaches the service.
fn ohne_einschluss(f: &Fall, welt: &Welt, n: &Schnittstelle, d: &Dienst) -> Urteil {
    let vorher = d.stand();
    let befehl = befehl_von(f, n, d, &welt.attrappe_gast());
    let roh: Vec<&str> = befehl.iter().map(String::as_str).collect();
    let ergebnis = aussen(&roh);
    // the stand-in reports in its answer line and ends with 0; the other programs end with 0 on an answer
    if f.braucht.is_empty() {
        let soll = format!("tcpfrage: OK {}", d.antwort());
        let zeile = ergebnis.1.trim();
        if zeile == soll && d.stand() == vorher + 1 {
            return Ok(());
        }
        return Err(format!("{}: got {zeile:?}, wanted {soll:?}", f.name));
    }
    erreicht(f.name, &ergebnis, d, vorher)
}

/// The same line in a profile that shares the network: it must reach the service. Returns whether it did.
fn mutant_erreicht(
    f: &Fall,
    welt: &Welt,
    mutant: &[String],
    n: &Schnittstelle,
    d: &Dienst,
) -> bool {
    let vorher = d.stand();
    let befehl = befehl_von(f, n, d, &welt.attrappe_gast());
    let roh: Vec<&str> = befehl.iter().map(String::as_str).collect();
    let ergebnis = im_einschluss(mutant, &roh);
    if f.braucht.is_empty() {
        ergebnis.1.trim() == format!("tcpfrage: OK {}", d.antwort()) && d.stand() == vorher + 1
    } else {
        erreicht(f.name, &ergebnis, d, vorher).is_ok()
    }
}

fn curl_pflicht() -> bool {
    std::env::var_os("EINSCHLUSS_CURL_PFLICHT").is_some_and(|w| w == "1")
}

/// Whether the program of the case exists on this host; says so when it does not (the case does not run).
fn programm_da(f: &Fall) -> bool {
    if f.braucht.is_empty() || Path::new(f.braucht).exists() {
        return true;
    }
    assert!(
        !curl_pflicht(),
        "{}: {} is missing and EINSCHLUSS_CURL_PFLICHT=1",
        f.name,
        f.braucht
    );
    eprintln!(
        "NETZ-UMGEHUNG: NICHT GELAUFEN {}: {} is missing on this host",
        f.name, f.braucht
    );
    false
}

/// The profile under test: the real one, or with `EINSCHLUSS_NETZ_OHNE_TRENNUNG=1` the one that shares the network.
fn profil_unter_test(welt: &Welt) -> Vec<String> {
    let args = welt.profil().argumente();
    if std::env::var_os("EINSCHLUSS_NETZ_OHNE_TRENNUNG").is_some_and(|w| w == "1") {
        eprintln!("NETZ-UMGEHUNG: the profile under test SHARES the network (switch of the test)");
        return ersetzt(&args, &["--unshare-net"], &["--share-net"]);
    }
    args
}

fn lauf_fall(index: usize) {
    let f = &FAELLE[index];
    if !programm_da(f) {
        return;
    }
    let welt = Welt::neu();
    let n = schnittstelle();
    eprintln!(
        "NETZ-UMGEHUNG: {} on interface {} ({}, {})",
        f.name,
        n.name,
        n.adresse,
        if n.echt {
            "real interface"
        } else {
            "no real interface: loopback"
        }
    );
    let dienst = Dienst::neu(&n.adresse);
    // 1. the control, outside any enclosure
    assert_eq!(
        ohne_einschluss(f, &welt, &n, &dienst),
        Ok(()),
        "the control outside the enclosure"
    );
    // 2. the real profile: the connect fails and only `lo` is there
    let args = profil_unter_test(&welt);
    assert_eq!(im_profil(f, &welt, &args, &n, &dienst), Ok(()));
    // 3. the counter probe: a profile that shares the network is reached by the same line, and the case turns red
    let geteilt = ersetzt(
        &welt.profil().argumente(),
        &["--unshare-net"],
        &["--share-net"],
    );
    assert!(
        mutant_erreicht(f, &welt, &geteilt, &n, &dienst),
        "{}: the line did not reach the service with a shared network: the case would be empty",
        f.name
    );
    assert!(
        im_profil(f, &welt, &geteilt, &n, &dienst).is_err(),
        "{}: the case stayed green with a shared network",
        f.name
    );
}

#[test]
fn curl_interface_of_the_host_does_not_get_out() {
    lauf_fall(0);
}

#[test]
fn curl_curlrc_with_interface_and_noproxy_does_not_get_out() {
    lauf_fall(1);
}

#[test]
fn curl_no_proxy_star_does_not_get_out() {
    lauf_fall(2);
}

#[test]
fn curl_env_unset_of_the_proxy_variables_does_not_get_out() {
    lauf_fall(3);
}

#[test]
fn direct_connect_with_bash_dev_tcp_does_not_get_out() {
    lauf_fall(4);
}

#[test]
fn direct_connect_of_the_stand_in_program_does_not_get_out() {
    lauf_fall(5);
}

#[test]
fn the_enclosure_has_no_interface_except_lo() {
    let welt = Welt::neu();
    assert_eq!(nur_lo(&profil_unter_test(&welt)), Ok(()));
    // the counter probe: with a shared network the enclosure sees the interfaces of the host (where the host has one)
    let n = schnittstelle();
    let geteilt = ersetzt(
        &welt.profil().argumente(),
        &["--unshare-net"],
        &["--share-net"],
    );
    let namen = schnittstellen_innen(&geteilt).expect("read the interfaces");
    if n.echt {
        assert!(
            namen.contains(&n.name),
            "a shared network shows {} (got {namen:?}): the check would be empty",
            n.name
        );
        assert!(nur_lo(&geteilt).is_err());
    }
}

#[test]
fn the_curl_cases_run_here_or_say_that_they_did_not() {
    // `curl` in the enclosure is the one of the host (`/usr` is bound), so the host decides. A system without it still
    // runs the two direct cases; this case makes the gap visible, and is red only where `EINSCHLUSS_CURL_PFLICHT=1`.
    let da = Path::new(CURL).exists();
    eprintln!(
        "NETZ-UMGEHUNG: curl cases {}",
        if da {
            "run"
        } else {
            "NICHT GELAUFEN (no curl)"
        }
    );
    assert!(
        da || !curl_pflicht(),
        "curl is missing and EINSCHLUSS_CURL_PFLICHT=1"
    );
}

#[test]
fn the_loopback_of_the_host_is_not_the_loopback_of_the_enclosure() {
    // The service of the host listens on `127.0.0.1`. In the enclosure `127.0.0.1` is its own `lo`, and nothing listens
    // there on that port. The control: outside the enclosure the same connect reaches the service.
    let welt = Welt::neu();
    let dienst = Dienst::neu("127.0.0.1");
    let args = profil_unter_test(&welt);
    let a = SocketAddr::from(([127, 0, 0, 1], dienst.port)).to_string();
    assert_eq!(
        welt.probe_aussen(&["tcpfrage", &a, &dienst.marke]),
        format!("tcpfrage: OK {}", dienst.antwort())
    );
    assert_eq!(dienst.stand(), 1);
    let zeile = welt.probe(&args, &["tcpfrage", &a, &dienst.marke]);
    assert_eq!(zeile, "tcpfrage: ERR ECONNREFUSED");
    assert_eq!(dienst.stand(), 1, "the enclosure added a connection");
}

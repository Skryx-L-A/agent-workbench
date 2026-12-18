//! Part a: the listener and the connections (contract `braind`, sections 2.1, 2.2 and 10.4). One thread per connection,
//! at most 64 at the same time, one request per connection.

use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::Fehlercode;
use crate::http::{self, Antwort, Koerperart, Lesefehler};
use crate::typen::grenzen;
use crate::weg::{self, Rahmen};

/// The stack of the thread of a connection.
const STAPEL: usize = 1_048_576;

/// Seconds an answer may take to be written.
const SCHREIB_S: u64 = 60;

/// Whether `adresse` is a loopback address (contract, section 2.1: any other address is an error of the call).
#[must_use]
pub fn ist_loopback(adresse: &SocketAddr) -> bool {
    match adresse.ip() {
        IpAddr::V4(a) => a == Ipv4Addr::LOCALHOST,
        IpAddr::V6(a) => a == Ipv6Addr::LOCALHOST,
    }
}

/// The stop of the server: a flag, and the address to knock on so that the blocking accept wakes up.
#[derive(Debug)]
pub struct Halt {
    gestoppt: AtomicBool,
}

impl Default for Halt {
    fn default() -> Self {
        Self::neu()
    }
}

impl Halt {
    /// A new stop, not set.
    #[must_use]
    pub fn neu() -> Self {
        Self {
            gestoppt: AtomicBool::new(false),
        }
    }

    /// Is the stop set?
    #[must_use]
    pub fn ist_gestoppt(&self) -> bool {
        self.gestoppt.load(Ordering::SeqCst)
    }

    /// Sets the stop and wakes the accept loop on `adresse`.
    pub fn anhalten(&self, adresse: SocketAddr) {
        self.gestoppt.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect_timeout(&adresse, Duration::from_secs(1));
    }
}

/// Counts a connection while it lives, also when its thread ends by a panic.
struct Zaehler(Arc<AtomicUsize>);

impl Drop for Zaehler {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Accepts connections until `halt` is set. A connection over the limit of 64 gets 503 `braind.ausgelastet` at once.
pub fn laufen(listener: &TcpListener, rahmen: &Arc<Rahmen>, halt: &Halt) {
    let offen = Arc::new(AtomicUsize::new(0));
    while !halt.ist_gestoppt() {
        let Ok((strom, _)) = listener.accept() else {
            thread::sleep(Duration::from_millis(10));
            continue;
        };
        if halt.ist_gestoppt() {
            break;
        }
        if offen.fetch_add(1, Ordering::SeqCst) >= grenzen::VERBINDUNGEN {
            offen.fetch_sub(1, Ordering::SeqCst);
            ablehnen(rahmen, &strom);
            continue;
        }
        let zaehler = Zaehler(Arc::clone(&offen));
        let rahmen = Arc::clone(rahmen);
        // when the thread cannot start, the closure and with it the counter are dropped
        let _ = thread::Builder::new().stack_size(STAPEL).spawn(move || {
            let _zaehler = zaehler;
            behandeln(&rahmen, &strom);
        });
    }
}

/// 503 `braind.ausgelastet`, with its line.
fn ablehnen(rahmen: &Rahmen, strom: &TcpStream) {
    let a = if rahmen.lage().konfig.betrieb.laeuft() {
        let status = Fehlercode::Ausgelastet.status();
        if weg::rahmenfehler_protokollieren(rahmen, status) {
            Antwort::fehler(Fehlercode::Ausgelastet)
        } else {
            Antwort::fehler(Fehlercode::Protokoll)
        }
    } else {
        Antwort::fehler(Fehlercode::BetriebAus)
    };
    senden(strom, &a);
}

fn senden(strom: &TcpStream, antwort: &Antwort) {
    let mut s = frist::Strom::mit_frist(strom, Duration::from_secs(SCHREIB_S));
    let _ = http::schreiben(&mut s, antwort);
    let _ = s.flush();
    let _ = strom.shutdown(Shutdown::Both);
}

/// The address of the source of a request: the last value of `X-Forwarded-For` (the entry of the proxy in front, which is
/// the only one that can connect to the loopback), and only when the peer is on the loopback; else the peer.
fn quelle(kopf: &[(String, String)], peer: Option<IpAddr>) -> String {
    let weitergeleitet = peer.is_some_and(|p| p.is_loopback());
    kopf.iter()
        .filter(|_| weitergeleitet)
        .rev()
        .find(|(n, _)| n == "x-forwarded-for")
        .and_then(|(_, w)| w.rsplit(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 64)
        .map_or_else(
            || peer.map(|p| p.to_string()).unwrap_or_default(),
            str::to_string,
        )
}

/// One connection: the head, the router with a reader of the body, the answer.
fn behandeln(rahmen: &Rahmen, tcp: &TcpStream) {
    let _ = tcp.set_nodelay(true);
    let peer = tcp.peer_addr().ok().map(|a| a.ip());
    let mut strom = frist::Strom::mit_frist(tcp, Duration::from_secs(grenzen::KOPF_S));
    let (mut anfrage, rest) = match http::lesen_kopf(&mut strom) {
        Ok(x) => x,
        Err(Lesefehler::Stumm) => {
            let _ = tcp.shutdown(Shutdown::Both);
            return;
        }
        Err(Lesefehler::Fehler(code, status)) => {
            let antwort = kopf_fehler(rahmen, code, status);
            senden(tcp, &antwort);
            return;
        }
    };
    anfrage.quelle = quelle(&anfrage.kopf, peer);
    let laenge = anfrage.laenge;
    let sekunden = Koerperart::von(anfrage.methode, &anfrage.pfad).sekunden();
    let mut lader = || {
        strom.ende_setzen(Instant::now() + Duration::from_secs(sekunden));
        http::lesen_koerper(&mut strom, laenge, &rest)
    };
    let antwort = weg::beantworte(rahmen, &anfrage, &mut lader);
    senden(tcp, &antwort);
}

/// The answer to a head that broke a rule of section 2.2: with the line when the service runs, 503 `braind.betrieb_aus`
/// without one when it does not.
fn kopf_fehler(rahmen: &Rahmen, code: Fehlercode, status: Option<u16>) -> Antwort {
    if !rahmen.lage().konfig.betrieb.laeuft() {
        return Antwort::fehler(Fehlercode::BetriebAus);
    }
    let antwort = status.map_or_else(
        || Antwort::fehler(code),
        |s| Antwort::fehler_status(s, code),
    );
    if weg::rahmenfehler_protokollieren(rahmen, antwort.status) {
        antwort
    } else {
        Antwort::fehler(Fehlercode::Protokoll)
    }
}

#[cfg(test)]
mod tests {
    use super::{Halt, ist_loopback, quelle};
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    fn adr(s: &str) -> SocketAddr {
        s.parse().expect("address")
    }

    #[test]
    fn only_loopback_is_allowed() {
        assert!(ist_loopback(&adr("127.0.0.1:8470")));
        assert!(ist_loopback(&adr("[::1]:8470")));
        assert!(!ist_loopback(&adr("0.0.0.0:8470")));
        assert!(!ist_loopback(&adr("192.168.1.2:8470")));
        assert!(!ist_loopback(&adr("127.0.0.2:8470")));
        assert!(!ist_loopback(&adr("[::]:8470")));
    }

    #[test]
    fn the_source_is_the_entry_of_the_proxy() {
        let peer = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(quelle(&[], peer), "127.0.0.1");
        let k = |w: &str| vec![("x-forwarded-for".to_string(), w.to_string())];
        assert_eq!(quelle(&k("9.9.9.9"), peer), "9.9.9.9");
        // the client may forge the first entries, the proxy adds the last one
        assert_eq!(quelle(&k("1.1.1.1, 9.9.9.9"), peer), "9.9.9.9");
        assert_eq!(quelle(&k(" "), peer), "127.0.0.1");
        assert_eq!(quelle(&k(&"a".repeat(65)), peer), "127.0.0.1");
        assert_eq!(quelle(&[], None), "");
        // a peer that is not on the loopback cannot vouch for the field
        let fremd = Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 7)));
        assert_eq!(quelle(&k("9.9.9.9"), fremd), "10.0.0.7");
        assert_eq!(quelle(&k("9.9.9.9"), None), "");
    }

    #[test]
    fn the_stop_is_a_flag() {
        let h = Halt::default();
        assert!(!h.ist_gestoppt());
        h.anhalten(adr("127.0.0.1:1"));
        assert!(h.ist_gestoppt());
    }
}

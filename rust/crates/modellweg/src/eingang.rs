//! The entrance of the harness over TCP (contract 8, section 17a.3, addendum E1): under Windows the model path binds its own
//! session port and checks every connection with the platform service before it reads a byte.
//!
//! - **Port.** Port 0 on `127.0.0.1`, then the same port on `[::1]`; if the second binding fails, both are given up and the
//!   pair is tried again, at most [`VERSUCHE_MAX`] times (the limit of the forwarder in contract windows-einschluss, rule 3).
//!   The ready line names the port: `{"bereit":true,"port":<n>}` and LF.
//! - **Peer.** For each accepted connection, before its first byte: the question `peer` with `tcp` (`lokal` is the port of
//!   this process, `fern` the port of the other side) to the platform service, at most [`PEER_FRIST`]. Only an answer with
//!   the own `sitzung` lets the connection through. Every other answer, an error and the deadline close the connection
//!   without an answer (fail closed), and the chain gets one line with a fixed code ([`Code::PeerFremdeSitzung`],
//!   [`Code::PeerFrist`], [`Code::PeerFehler`]).
//!
//! Everything here is built on every system: the decision from the answer is a pure function, and the platform service is a
//! trait ([`Plattform`]), so the Mac tests the entrance against a stand-in. Only [`SteuerPipe`] reaches the real service,
//! through `winsys` (a fixed error outside Windows).

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use serde_json::{Map, Value};

use crate::aufruf::kennung_ok;
use crate::codes::Code;
use crate::json::lies_streng;

/// At most this many attempts to bind the pair on the same port.
pub const VERSUCHE_MAX: u32 = 5;
/// The deadline of the answer to `peer` (contract windows-einschluss, "Peer-Pruefung je Verbindung").
pub const PEER_FRIST: Duration = Duration::from_millis(500);
/// At most this many questions to the platform service at once, the ones past their deadline included. A question whose
/// deadline passed may keep its thread until the pipe gives up (3 s in `winsys`); beyond this limit a connection is refused
/// at once with [`Code::PeerFehler`], so a flood of connections never piles up threads.
pub const FRAGEN_MAX: usize = 64;
/// The code of the platform service for a process outside every run; for the entrance that is a foreign session.
pub const PEER_UNBEKANNT: &str = "dienst.peer_unbekannt";

/// The two listeners of the session port.
#[derive(Debug)]
pub struct Paar {
    /// The listener on `127.0.0.1`.
    pub v4: TcpListener,
    /// The listener on `[::1]`.
    pub v6: TcpListener,
    /// The port of both.
    pub port: u16,
}

/// Binds the session port: port 0 on `127.0.0.1`, the same port on `[::1]`, at most [`VERSUCHE_MAX`] attempts.
///
/// # Errors
/// The first binding on `127.0.0.1` fails, or no attempt found a port that was free on both (`mw.socket_belegt`).
pub fn binden() -> io::Result<Paar> {
    binden_mit(
        || TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))),
        |port| TcpListener::bind(SocketAddr::from((Ipv6Addr::LOCALHOST, port))),
    )
}

/// [`binden`] with the two bindings handed in (the seam of the tests). The listeners must lie on exactly `127.0.0.1` and
/// `[::1]` with the same port, not 0; anything else counts as a failed attempt.
///
/// # Errors
/// As [`binden`].
pub fn binden_mit(
    mut v4: impl FnMut() -> io::Result<TcpListener>,
    mut v6: impl FnMut(u16) -> io::Result<TcpListener>,
) -> io::Result<Paar> {
    let mut letzter: io::Error = io::ErrorKind::AddrInUse.into();
    for _ in 0..VERSUCHE_MAX {
        let l4 = v4()?;
        let a4 = l4.local_addr()?;
        if a4.ip() != IpAddr::V4(Ipv4Addr::LOCALHOST) || a4.port() == 0 {
            return Err(io::ErrorKind::AddrNotAvailable.into());
        }
        match v6(a4.port()) {
            Ok(l6) => {
                let a6 = l6.local_addr()?;
                if a6.ip() == IpAddr::V6(Ipv6Addr::LOCALHOST) && a6.port() == a4.port() {
                    return Ok(Paar {
                        v4: l4,
                        v6: l6,
                        port: a4.port(),
                    });
                }
                letzter = io::ErrorKind::AddrNotAvailable.into();
            }
            Err(e) => letzter = e,
        }
    }
    Err(letzter)
}

/// The ready line of the entrance with its port and the LF.
#[must_use]
pub fn bereit_zeile(port: u16) -> String {
    format!("{{\"bereit\":true,\"port\":{port}}}\n")
}

/// The request `peer` with `tcp` (without LF): `lokal` is the port of this process, `fern` the port of the other side.
#[must_use]
pub fn peer_anfrage(lokal: u16, fern: u16) -> Vec<u8> {
    format!("{{\"op\":\"peer\",\"tcp\":{{\"lokal\":{lokal},\"fern\":{fern}}}}}").into_bytes()
}

/// The two ports of a connection for `peer`: both ends on loopback of the same family, no port 0. `None` otherwise.
#[must_use]
pub fn ports(lokal: SocketAddr, fern: SocketAddr) -> Option<(u16, u16)> {
    let gleich = matches!(
        (lokal.ip(), fern.ip()),
        (IpAddr::V4(_), IpAddr::V4(_)) | (IpAddr::V6(_), IpAddr::V6(_))
    );
    let gut = gleich
        && lokal.ip().is_loopback()
        && fern.ip().is_loopback()
        && lokal.port() != 0
        && fern.port() != 0;
    gut.then_some((lokal.port(), fern.port()))
}

/// The keys of a positive answer to `peer`.
const ANTWORT_JA: [&str; 5] = ["ok", "pid", "sid", "sitzung", "start"];
/// The keys of a refusal of the platform service.
const ANTWORT_NEIN: [&str; 2] = ["code", "ok"];

/// Whether the object has exactly the keys `namen` (sorted).
fn genau(o: &Map<String, Value>, namen: &[&str]) -> bool {
    o.len() == namen.len() && o.keys().map(String::as_str).eq(namen.iter().copied())
}

/// The decision from the answer line of the platform service (without LF) for the own session `sitzung`, as a pure function.
///
/// - `{"ok":true,"pid":…,"start":…,"sid":…,"sitzung":…}` with exactly these keys, `pid` 1 to 4 294 967 295, `start` an
///   integer from 0, `sid` an app container SID, `sitzung` a name: `Ok` for the own session, else
///   [`Code::PeerFremdeSitzung`].
/// - `{"ok":false,"code":"dienst.peer_unbekannt"}` (no run, a foreign person): [`Code::PeerFremdeSitzung`].
/// - Every other line (another code, a further or missing key, a float for an integer, a doubled key, no JSON):
///   [`Code::PeerFehler`].
///
/// # Errors
/// The code of the refusal.
pub fn entscheiden(antwort: &[u8], sitzung: &str) -> Result<(), Code> {
    let Some(Value::Object(o)) = lies_streng(antwort) else {
        return Err(Code::PeerFehler);
    };
    match o.get("ok") {
        Some(Value::Bool(true)) if genau(&o, &ANTWORT_JA) => {
            let pid = o["pid"]
                .as_u64()
                .is_some_and(|p| (1..=u64::from(u32::MAX)).contains(&p));
            let start = o["start"].as_u64().is_some();
            let sid = o["sid"]
                .as_str()
                .is_some_and(|s| winsys::Sid::aus_text(s).is_ok_and(|sid| sid.ist_appcontainer()));
            let Some(peer) = o["sitzung"].as_str().filter(|s| kennung_ok(s)) else {
                return Err(Code::PeerFehler);
            };
            if !(pid && start && sid) {
                Err(Code::PeerFehler)
            } else if peer == sitzung {
                Ok(())
            } else {
                Err(Code::PeerFremdeSitzung)
            }
        }
        Some(Value::Bool(false)) if genau(&o, &ANTWORT_NEIN) => {
            if o["code"].as_str() == Some(PEER_UNBEKANNT) {
                Err(Code::PeerFremdeSitzung)
            } else {
                Err(Code::PeerFehler)
            }
        }
        _ => Err(Code::PeerFehler),
    }
}

/// The platform service as the entrance sees it: one request line out, one answer line back.
pub trait Plattform: Send + Sync {
    /// Sends `anfrage` (without LF) and returns the answer line without its LF; `None` for every failure (no service, a
    /// foreign owner of the pipe, a torn connection, a line past its limit).
    fn frage(&self, anfrage: &[u8]) -> Option<Vec<u8>>;
}

/// The real platform service: the control pipe `\\.\pipe\wb-plattform`, whose instance must belong to
/// `NT SERVICE\wb-plattform` before the first byte goes out (`winsys::steuer_anfrage`). Outside Windows every question fails.
#[derive(Debug, Clone, Copy, Default)]
pub struct SteuerPipe;

impl Plattform for SteuerPipe {
    fn frage(&self, anfrage: &[u8]) -> Option<Vec<u8>> {
        let besitzer = winsys::konto_sid(winsys::PLATTFORM_KONTO).ok()?;
        winsys::steuer_anfrage(winsys::STEUER_PIPE, &besitzer, anfrage).ok()
    }
}

/// One place among the open questions; dropping it frees the place, also when its thread never ran.
struct Offen(Arc<AtomicUsize>);

impl Offen {
    fn nimm(zahl: &Arc<AtomicUsize>) -> Option<Self> {
        zahl.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
            (n < FRAGEN_MAX).then_some(n + 1)
        })
        .ok()
        .map(|_| Self(Arc::clone(zahl)))
    }
}

impl Drop for Offen {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The check of the entrance for one process: its platform service, its session and the deadline.
pub struct Pruefer {
    plattform: Arc<dyn Plattform>,
    sitzung: String,
    frist: Duration,
    offen: Arc<AtomicUsize>,
}

impl Pruefer {
    /// The check for the session `sitzung` with [`PEER_FRIST`].
    #[must_use]
    pub fn neu(plattform: Arc<dyn Plattform>, sitzung: String) -> Self {
        Self::mit_frist(plattform, sitzung, PEER_FRIST)
    }

    /// The check with another deadline (the seam of the tests).
    #[must_use]
    pub fn mit_frist(plattform: Arc<dyn Plattform>, sitzung: String, frist: Duration) -> Self {
        Self {
            plattform,
            sitzung,
            frist,
            offen: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// The check of one connection before its first byte: its two ports, the question `peer`, the decision.
    ///
    /// # Errors
    /// The code of the refusal.
    pub fn pruefe(&self, strom: &TcpStream) -> Result<(), Code> {
        let (Ok(lokal), Ok(fern)) = (strom.local_addr(), strom.peer_addr()) else {
            return Err(Code::PeerFehler);
        };
        let (lokal, fern) = ports(lokal, fern).ok_or(Code::PeerFehler)?;
        let antwort = self.frage(peer_anfrage(lokal, fern))?;
        entscheiden(&antwort, &self.sitzung)
    }

    /// The question with its deadline: it runs in a thread of its own, and the answer counts only within the deadline.
    ///
    /// # Errors
    /// [`Code::PeerFrist`] past the deadline, [`Code::PeerFehler`] for a failed question, a thread that could not start or
    /// too many open questions.
    pub fn frage(&self, anfrage: Vec<u8>) -> Result<Vec<u8>, Code> {
        let platz = Offen::nimm(&self.offen).ok_or(Code::PeerFehler)?;
        let plattform = Arc::clone(&self.plattform);
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .spawn(move || {
                let antwort = plattform.frage(&anfrage);
                drop(platz);
                let _ = tx.send(antwort);
            })
            .map_err(|_| Code::PeerFehler)?;
        match rx.recv_timeout(self.frist) {
            Ok(Some(antwort)) => Ok(antwort),
            Ok(None) | Err(RecvTimeoutError::Disconnected) => Err(Code::PeerFehler),
            Err(RecvTimeoutError::Timeout) => Err(Code::PeerFrist),
        }
    }

    /// How many questions are open now (for the tests of the limit).
    #[must_use]
    pub fn offen(&self) -> usize {
        self.offen.load(Ordering::SeqCst)
    }
}

/// One accepted connection: the check before its first byte, then `weiter` serves it. A refused connection is shut down
/// without a byte, and `abweisen` writes the line with the code.
pub fn verbindung(
    strom: TcpStream,
    pruefer: &Pruefer,
    weiter: impl FnOnce(TcpStream),
    abweisen: impl FnOnce(Code),
) {
    match pruefer.pruefe(&strom) {
        Ok(()) => weiter(strom),
        Err(code) => {
            let _ = strom.shutdown(Shutdown::Both);
            drop(strom);
            abweisen(code);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::{Duration, Instant};

    use super::{
        FRAGEN_MAX, PEER_FRIST, Plattform, Pruefer, VERSUCHE_MAX, bereit_zeile, binden, binden_mit,
        entscheiden, peer_anfrage, ports, verbindung,
    };
    use crate::codes::Code;

    const SID: &str = "S-1-15-2-1-2-3-4-5-6-7";

    fn ja(sitzung: &str) -> Vec<u8> {
        format!(
            "{{\"ok\":true,\"pid\":4242,\"start\":133000000000000000,\"sid\":\"{SID}\",\"sitzung\":\"{sitzung}\"}}"
        )
        .into_bytes()
    }

    /// A stand-in of the platform service: it remembers every request and answers after `warte` with `antwort`.
    struct Attrappe {
        antwort: Option<Vec<u8>>,
        warte: Duration,
        anfragen: Mutex<Vec<Vec<u8>>>,
    }

    impl Attrappe {
        fn neu(antwort: Option<Vec<u8>>, warte: Duration) -> Arc<Self> {
            Arc::new(Self {
                antwort,
                warte,
                anfragen: Mutex::new(Vec::new()),
            })
        }
    }

    impl Plattform for Attrappe {
        fn frage(&self, anfrage: &[u8]) -> Option<Vec<u8>> {
            self.anfragen.lock().expect("lock").push(anfrage.to_vec());
            std::thread::sleep(self.warte);
            self.antwort.clone()
        }
    }

    /// A connected pair on loopback: the accepted side (the side of the model path) and the client.
    fn paar(adresse: SocketAddr) -> (TcpStream, TcpStream) {
        let l = TcpListener::bind(adresse).expect("bind");
        let klient = TcpStream::connect(l.local_addr().expect("addr")).expect("connect");
        let (angenommen, _) = l.accept().expect("accept");
        (angenommen, klient)
    }

    #[test]
    fn the_own_session_and_nothing_else() {
        assert_eq!(entscheiden(&ja("s-1"), "s-1"), Ok(()));
        assert_eq!(entscheiden(&ja("s-2"), "s-1"), Err(Code::PeerFremdeSitzung));
        assert_eq!(
            entscheiden(br#"{"ok":false,"code":"dienst.peer_unbekannt"}"#, "s-1"),
            Err(Code::PeerFremdeSitzung)
        );
        for code in [
            "dienst.intern",
            "dienst.grenze",
            "dienst.json_ungueltig",
            "peer_unbekannt",
        ] {
            let zeile = format!("{{\"ok\":false,\"code\":\"{code}\"}}");
            assert_eq!(
                entscheiden(zeile.as_bytes(), "s-1"),
                Err(Code::PeerFehler),
                "{code}"
            );
        }
    }

    #[test]
    fn an_answer_outside_the_closed_form_is_an_error() {
        let gut = String::from_utf8(ja("s-1")).expect("utf8");
        let schlecht = [
            String::new(),
            "null".to_owned(),
            "[]".to_owned(),
            "{}".to_owned(),
            r#"{"ok":true}"#.to_owned(),
            gut.replace("4242", "4242.0"),
            gut.replace("4242", "0"),
            gut.replace("4242", "4294967296"),
            gut.replace("4242", "-1"),
            gut.replace("133000000000000000", "-1"),
            gut.replace("133000000000000000", "1.5"),
            gut.replace(SID, "S-1-5-21-1-2-3-1001"),
            gut.replace(SID, "kein-sid"),
            gut.replace("\"s-1\"", "\"S-1\""),
            gut.replace("\"s-1\"", "1"),
            gut.replace('}', ",\"mehr\":1}"),
            gut.replace("\"ok\":true,", "\"ok\":true,\"ok\":true,"),
            gut.replace("\"ok\":true", "\"ok\":1"),
            format!("{gut}x"),
            format!("\u{feff}{gut}"),
            r#"{"ok":false}"#.to_owned(),
            r#"{"ok":false,"code":"dienst.peer_unbekannt","mehr":1}"#.to_owned(),
            r#"{"ok":false,"code":1}"#.to_owned(),
        ];
        for zeile in schlecht {
            assert_eq!(
                entscheiden(zeile.as_bytes(), "s-1"),
                Err(Code::PeerFehler),
                "{zeile}"
            );
        }
        let mut kaputt = ja("s-1");
        kaputt.push(0xff);
        assert_eq!(entscheiden(&kaputt, "s-1"), Err(Code::PeerFehler));
    }

    #[test]
    fn the_request_and_the_ready_line() {
        assert_eq!(
            peer_anfrage(41001, 50123),
            br#"{"op":"peer","tcp":{"lokal":41001,"fern":50123}}"#.to_vec()
        );
        assert_eq!(bereit_zeile(41001), "{\"bereit\":true,\"port\":41001}\n");
        let wert: serde_json::Value =
            serde_json::from_slice(&peer_anfrage(1, 65535)).expect("json");
        assert_eq!(wert["tcp"]["lokal"], 1);
        assert_eq!(wert["tcp"]["fern"], 65535);
    }

    #[test]
    fn the_ports_need_loopback_of_one_family() {
        let a = |s: &str| s.parse::<SocketAddr>().expect("addr");
        assert_eq!(
            ports(a("127.0.0.1:41001"), a("127.0.0.1:50123")),
            Some((41001, 50123))
        );
        assert_eq!(
            ports(a("[::1]:41001"), a("[::1]:50123")),
            Some((41001, 50123))
        );
        assert_eq!(ports(a("127.0.0.1:41001"), a("[::1]:50123")), None);
        assert_eq!(ports(a("127.0.0.1:41001"), a("192.0.2.1:50123")), None);
        assert_eq!(ports(a("192.0.2.1:41001"), a("127.0.0.1:50123")), None);
        assert_eq!(ports(a("127.0.0.1:0"), a("127.0.0.1:50123")), None);
        assert_eq!(ports(a("127.0.0.1:41001"), a("127.0.0.1:0")), None);
    }

    /// The real binding: one port on both addresses, and a connection on each reaches its listener.
    #[test]
    fn the_pair_has_one_port() {
        let p = binden().expect("pair");
        assert_ne!(p.port, 0);
        assert_eq!(
            p.v4.local_addr().expect("v4"),
            SocketAddr::from((Ipv4Addr::LOCALHOST, p.port))
        );
        assert_eq!(
            p.v6.local_addr().expect("v6"),
            SocketAddr::from((Ipv6Addr::LOCALHOST, p.port))
        );
        let _k4 = TcpStream::connect((Ipv4Addr::LOCALHOST, p.port)).expect("connect v4");
        let _k6 = TcpStream::connect((Ipv6Addr::LOCALHOST, p.port)).expect("connect v6");
        assert!(p.v4.accept().is_ok());
        assert!(p.v6.accept().is_ok());
    }

    /// A taken port on `[::1]` makes a new attempt; after [`VERSUCHE_MAX`] attempts the binding gives up.
    #[test]
    fn a_taken_port_is_tried_again_and_then_given_up() {
        let versuche = AtomicUsize::new(0);
        let p = binden_mit(
            || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)),
            |port| {
                if versuche.fetch_add(1, Ordering::SeqCst) < 2 {
                    Err(std::io::ErrorKind::AddrInUse.into())
                } else {
                    TcpListener::bind((Ipv6Addr::LOCALHOST, port))
                }
            },
        )
        .expect("third attempt");
        assert_eq!(versuche.load(Ordering::SeqCst), 3);
        assert_eq!(p.v6.local_addr().expect("v6").port(), p.port);

        let versuche = AtomicUsize::new(0);
        let fehler = binden_mit(
            || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)),
            |_| {
                versuche.fetch_add(1, Ordering::SeqCst);
                Err(std::io::ErrorKind::AddrInUse.into())
            },
        )
        .expect_err("no pair");
        assert_eq!(fehler.kind(), std::io::ErrorKind::AddrInUse);
        assert_eq!(versuche.load(Ordering::SeqCst), VERSUCHE_MAX as usize);

        // a listener on another address or another port never counts as the pair
        let fehler = binden_mit(
            || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)),
            |_| TcpListener::bind((Ipv6Addr::LOCALHOST, 0)),
        )
        .expect_err("other port");
        assert_eq!(fehler.kind(), std::io::ErrorKind::AddrNotAvailable);
    }

    /// The question carries the ports of the connection (`lokal` the side of the model path); the own session passes and the
    /// connection is served with its bytes unread.
    #[test]
    fn the_own_session_is_served() {
        let attrappe = Attrappe::neu(Some(ja("s-1")), Duration::ZERO);
        let pruefer = Pruefer::neu(attrappe.clone(), "s-1".to_owned());
        let (angenommen, mut klient) = paar(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)));
        let lokal = angenommen.local_addr().expect("lokal").port();
        let fern = klient.local_addr().expect("fern").port();
        klient.write_all(b"POST").expect("write");
        let mut bedient = None;
        verbindung(
            angenommen,
            &pruefer,
            |s| bedient = Some(s),
            |c| panic!("refused: {c:?}"),
        );
        let mut s = bedient.expect("served");
        let mut vier = [0; 4];
        s.read_exact(&mut vier).expect("read");
        assert_eq!(&vier, b"POST");
        assert_eq!(
            *attrappe.anfragen.lock().expect("lock"),
            vec![peer_anfrage(lokal, fern)]
        );
    }

    /// Every refusal shuts the connection down without a byte and names its code: a foreign session, an error, the deadline.
    #[test]
    fn a_refusal_sends_nothing() {
        let faelle: [(Option<Vec<u8>>, Duration, Code); 4] = [
            (Some(ja("s-2")), Duration::ZERO, Code::PeerFremdeSitzung),
            (
                Some(br#"{"ok":false,"code":"dienst.intern"}"#.to_vec()),
                Duration::ZERO,
                Code::PeerFehler,
            ),
            (None, Duration::ZERO, Code::PeerFehler),
            (Some(ja("s-1")), Duration::from_millis(400), Code::PeerFrist),
        ];
        for adresse in [
            SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            SocketAddr::from((Ipv6Addr::LOCALHOST, 0)),
        ] {
            for (antwort, warte, erwartet) in faelle.clone() {
                let pruefer = Pruefer::mit_frist(
                    Attrappe::neu(antwort, warte),
                    "s-1".to_owned(),
                    Duration::from_millis(100),
                );
                let (angenommen, mut klient) = paar(adresse);
                let mut code = None;
                verbindung(
                    angenommen,
                    &pruefer,
                    |_| panic!("served"),
                    |c| code = Some(c),
                );
                assert_eq!(code, Some(erwartet));
                klient
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .expect("timeout");
                let mut rest = Vec::new();
                let _ = klient.read_to_end(&mut rest);
                assert!(rest.is_empty(), "{rest:?}");
            }
        }
    }

    /// The deadline of the real check is 500 ms: a service that answers later is refused after about that time, not after
    /// its answer.
    #[test]
    fn the_deadline_is_kept() {
        assert_eq!(PEER_FRIST, Duration::from_millis(500));
        let pruefer = Pruefer::neu(
            Attrappe::neu(Some(ja("s-1")), Duration::from_secs(2)),
            "s-1".to_owned(),
        );
        let beginn = Instant::now();
        assert_eq!(pruefer.frage(b"{}".to_vec()), Err(Code::PeerFrist));
        let dauer = beginn.elapsed();
        assert!(dauer >= Duration::from_millis(500), "{dauer:?}");
        assert!(dauer < Duration::from_millis(1500), "{dauer:?}");
    }

    /// The open questions are bounded: past [`FRAGEN_MAX`] a question is refused at once, and a place is free again once its
    /// question ended.
    #[test]
    fn the_open_questions_are_bounded() {
        let pruefer = Arc::new(Pruefer::mit_frist(
            Attrappe::neu(Some(ja("s-1")), Duration::from_secs(3)),
            "s-1".to_owned(),
            Duration::from_millis(5),
        ));
        for _ in 0..FRAGEN_MAX {
            assert_eq!(pruefer.frage(b"{}".to_vec()), Err(Code::PeerFrist));
        }
        assert_eq!(pruefer.offen(), FRAGEN_MAX);
        let beginn = Instant::now();
        assert_eq!(pruefer.frage(b"{}".to_vec()), Err(Code::PeerFehler));
        assert!(beginn.elapsed() < Duration::from_millis(200));
        let (tx, rx) = mpsc::channel();
        let p = Arc::clone(&pruefer);
        std::thread::spawn(move || {
            while p.offen() > 0 {
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(5))
            .expect("places free again");
    }

    /// Outside Windows the real control pipe fails every question, so the check refuses (fail closed).
    #[cfg(not(windows))]
    #[test]
    fn without_windows_the_pipe_refuses() {
        use super::SteuerPipe;
        assert_eq!(SteuerPipe.frage(b"{}"), None);
        let pruefer = Pruefer::neu(Arc::new(SteuerPipe), "s-1".to_owned());
        let (angenommen, _klient) = paar(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)));
        assert_eq!(pruefer.pruefe(&angenommen), Err(Code::PeerFehler));
    }
}

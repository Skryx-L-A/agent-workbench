//! Unit tests of the adapter git (contract `rust/spec/git-adapter/README.md`): the form of the block, the stages G1 to G7
//! without a target, the reader of a request, and the call against a stand-in on 127.0.0.1 (G8, G9).
#![allow(
    clippy::many_single_char_names,
    reason = "a, k, h, l, s: request, configuration, holder part, listener, stream"
)]

use std::collections::BTreeMap;
use std::io::{self, Cursor, Read, Write};
use std::net::TcpListener;
use std::sync::Mutex;
use std::thread;

use super::{
    Aktualisierung, Anfrage, Art, Bindung, Code, Dienst, Freigaben, Halterteil, Http, Konfig,
    anfrage_lesen, bearbeiten, befehle, kennung_form, pruefen, push_optionen, verweise, zuordnen,
};
use crate::b64;
use crate::geheim::Geheim;

const P1: &str = "wbgit_00000000000000000000000000000001";
const P2: &str = "wbgit_00000000000000000000000000000002";
const WERT: &[u8] = b"synth-wert-4f1c8a2e9d7b";
const NEU: &str = "1111111111111111111111111111111111111111";
const NULL: &str = "0000000000000000000000000000000000000000";

fn konfig_text(port: u16) -> String {
    format!(
        r#"{{"ziele":{{"eins":{{"host":"127.0.0.1","port":{port},"tls":false,"benutzer":"oauth2","schluessel":"anmeldung.git-eins","platzhalter":"{P1}","projekte":{{"gruppe/repo":"101"}},"geschuetzt":["master","develop"],"ticket_im_zweig":false}},"zwei":{{"host":"localhost","port":{port},"tls":false,"benutzer":"oauth2","schluessel":"anmeldung.git-zwei","platzhalter":"{P2}","projekte":{{"gruppe/repo":"102"}},"geschuetzt":[],"ticket_im_zweig":true}}}}}}"#
    )
}

fn konfig(port: u16) -> Konfig {
    Konfig::lesen(konfig_text(port).as_bytes()).expect("form")
}

fn basic(p: &str) -> String {
    format!("Basic {}", b64::kodieren(format!("wb:{p}").as_bytes()))
}

fn anfrage(
    methode: &str,
    pfad: &str,
    host: &str,
    auth: Option<&str>,
    art: Option<&str>,
    koerper: &[u8],
) -> Anfrage {
    let mut kopf = vec![("host".to_owned(), host.to_owned())];
    if let Some(a) = auth {
        kopf.push(("authorization".to_owned(), a.to_owned()));
    }
    if let Some(a) = art {
        kopf.push(("content-type".to_owned(), a.to_owned()));
    }
    Anfrage {
        methode: methode.to_owned(),
        pfad: pfad.to_owned(),
        host: host.to_owned(),
        kopf,
        koerper: koerper.to_vec(),
    }
}

fn pkt(s: &str) -> Vec<u8> {
    format!("{:04x}{s}", s.len() + 4).into_bytes()
}

fn schub(befehle: &[(&str, &str, &str)]) -> Vec<u8> {
    schub_mit(befehle, &[])
}

/// The body of a push with push options as git sends them for `-o`.
fn schub_mit(befehle: &[(&str, &str, &str)], optionen: &[&str]) -> Vec<u8> {
    let mut b = Vec::new();
    for (i, (alt, neu, r)) in befehle.iter().enumerate() {
        let zusatz = match (i, optionen.is_empty()) {
            (0, true) => "\0report-status side-band-64k",
            (0, false) => "\0report-status side-band-64k push-options",
            _ => "",
        };
        b.extend(pkt(&format!("{alt} {neu} {r}{zusatz}\n")));
    }
    b.extend_from_slice(b"0000");
    if !optionen.is_empty() {
        for o in optionen {
            b.extend(pkt(o));
        }
        b.extend_from_slice(b"0000");
    }
    b.extend_from_slice(b"PACK\0\0\0\x02");
    b
}

const SCHIEBEN: &str = "application/x-git-receive-pack-request";
const HOLEN: &str = "application/x-git-upload-pack-request";

fn schub_anfrage(host: &str, p: &str, befehle: &[(&str, &str, &str)]) -> Anfrage {
    schub_anfrage_mit(host, p, befehle, &[])
}

fn schub_anfrage_mit(
    host: &str,
    p: &str,
    befehle: &[(&str, &str, &str)],
    optionen: &[&str],
) -> Anfrage {
    anfrage(
        "POST",
        "/gruppe/repo.git/git-receive-pack",
        host,
        Some(&basic(p)),
        Some(SCHIEBEN),
        &schub_mit(befehle, optionen),
    )
}

#[test]
fn konfig_form() {
    let gut = konfig_text(9);
    assert!(Konfig::lesen(gut.as_bytes()).is_ok());
    let k = konfig(9);
    assert_eq!(k.nach_host("127.0.0.1").map(|(n, _)| n), Some("eins"));
    assert_eq!(k.nach_host("fremd.example.invalid"), None);
    for (alt, neu) in [
        (r#""host":"localhost""#, r#""host":"git.example.invalid""#),
        (P2, P1),
        (r#""host":"localhost""#, r#""host":"127.0.0.1""#),
        (
            r#""ticket_im_zweig":true}"#,
            r#""ticket_im_zweig":true,"x":1}"#,
        ),
        (r#""ticket_im_zweig":true"#, r#""ticket_im_zweig":null"#),
        (
            r#""ticket_im_zweig":true}"#,
            r#""ticket_im_zweig":true,"ca":null}"#,
        ),
        (r#""102""#, r#""101""#),
        (r#""102""#, r#""r zwei""#),
        (r#""102""#, r#""r-zwei""#),
        (r#""102""#, r#""123456789012345678901""#),
        (r#""102""#, "7"),
        (r#""anmeldung.git-zwei""#, r#""mcp.zwei""#),
        (r#""anmeldung.git-zwei""#, r#""anmeldung.git-Zwei""#),
        (
            r#""projekte":{"gruppe/repo":"102"},"geschuetzt":[]"#,
            r#""projekte":{},"geschuetzt":[]"#,
        ),
        (
            r#""projekte":{"gruppe/repo":"102"},"geschuetzt":[]"#,
            r#""projekte":{"gruppe/repo.git":"102"},"geschuetzt":[]"#,
        ),
        (
            r#""projekte":{"gruppe/repo":"102"},"geschuetzt":[]"#,
            r#""projekte":{"gruppe/../x":"102"},"geschuetzt":[]"#,
        ),
        (
            r#""projekte":{"gruppe/repo":"102"},"geschuetzt":[]"#,
            r#""projekte":{"a":"r-a","b":"r-a"},"geschuetzt":[]"#,
        ),
        (
            r#""projekte":{"gruppe/repo":"102"},"geschuetzt":[]"#,
            r#""projekte":["gruppe/repo"],"geschuetzt":[]"#,
        ),
        (r#""geschuetzt":[]"#, r#""geschuetzt":["refs/heads/x"]"#),
        (P2, "wbgit_0000000000000000000000000000000G"),
        (P2, "wbgit_000"),
        (
            r#""benutzer":"oauth2","schluessel":"anmeldung.git-zwei""#,
            r#""benutzer":"a b","schluessel":"anmeldung.git-zwei""#,
        ),
    ] {
        assert!(gut.contains(alt), "{alt}");
        let schlecht = gut.replacen(alt, neu, 1);
        assert_eq!(
            Konfig::lesen(schlecht.as_bytes()),
            Err(Code::Konfig),
            "{neu}"
        );
    }
    assert_eq!(Konfig::lesen(br#"{"ziele":{}}"#), Err(Code::Konfig));
    assert_eq!(
        Konfig::lesen(b"{\"ziele\":{},\"ziele\":{}}"),
        Err(Code::Konfig)
    );
    // the company target over TLS with the truststore of the system: no own CA in the block (contract, section 4)
    let tls = gut.replacen(
        r#""host":"localhost","port":9,"tls":false"#,
        r#""host":"git.example.invalid","port":9,"tls":true"#,
        1,
    );
    let k = Konfig::lesen(tls.as_bytes()).expect("tls form");
    assert_eq!(
        k.nach_host("git.example.invalid")
            .map(|(_, z)| (z.tls, z.projekte.get("gruppe/repo").map(String::as_str))),
        Some((true, Some("102")))
    );
}

#[test]
fn stufen_ohne_ziel() {
    let k = konfig(9);
    let ok = |a: &Anfrage| pruefen(&k, a).map(|g| (g.name.to_owned(), g.projekt.clone(), g.dienst));
    let werbung = anfrage(
        "GET",
        "/gruppe/repo.git/info/refs?service=git-upload-pack",
        "127.0.0.1",
        Some(&basic(P1)),
        None,
        b"",
    );
    assert_eq!(
        ok(&werbung),
        Ok(("eins".to_owned(), "gruppe/repo".to_owned(), Dienst::Werbung))
    );
    let bearer = anfrage(
        "GET",
        "/gruppe/repo/info/refs?service=git-receive-pack",
        "127.0.0.1",
        Some(&format!("Bearer {P1}")),
        None,
        b"",
    );
    assert_eq!(ok(&bearer).map(|g| g.2), Ok(Dienst::Werbung));
    let holen = anfrage(
        "POST",
        "/gruppe/repo.git/git-upload-pack",
        "127.0.0.1",
        Some(&basic(P1)),
        Some(HOLEN),
        b"0000",
    );
    assert_eq!(ok(&holen).map(|g| g.2), Ok(Dienst::Holen));
    let gut = schub_anfrage(
        "127.0.0.1",
        P1,
        &[(NULL, NEU, "refs/heads/feature/ABC-12-anmeldung")],
    );
    assert_eq!(ok(&gut).map(|g| g.2), Ok(Dienst::Schieben));

    // G2: a host of no target
    let fremd = anfrage(
        "GET",
        "/gruppe/repo.git/info/refs?service=git-upload-pack",
        "fremd.example.invalid",
        Some(&basic(P1)),
        None,
        b"",
    );
    assert_eq!(ok(&fremd), Err(Code::ZielUnbekannt));
    // G3: no head is the challenge; an unknown placeholder and the placeholder of the other target are refused
    let ohne = anfrage(
        "GET",
        "/gruppe/repo.git/info/refs?service=git-upload-pack",
        "127.0.0.1",
        None,
        None,
        b"",
    );
    assert_eq!(ok(&ohne), Err(Code::Anmeldung));
    for falsch in [
        basic("wbgit_ffffffffffffffffffffffffffffffff"),
        basic(P2),
        format!("Bearer {P2}"),
        "Basic kaputt".to_owned(),
        format!("Token {P1}"),
        String::from_utf8(WERT.to_vec()).expect("utf-8"),
    ] {
        let a = anfrage(
            "GET",
            "/gruppe/repo.git/info/refs?service=git-upload-pack",
            "127.0.0.1",
            Some(&falsch),
            None,
            b"",
        );
        assert_eq!(ok(&a), Err(Code::PlatzhalterUnbekannt), "{falsch}");
    }
    let mut doppelt = werbung.clone();
    doppelt.kopf.push(("authorization".to_owned(), basic(P1)));
    assert_eq!(ok(&doppelt), Err(Code::PlatzhalterUnbekannt));
}

#[test]
fn stufen_pfad_und_zweig() {
    let k = konfig(9);
    let ok = |a: &Anfrage| pruefen(&k, a).map(|g| (g.name.to_owned(), g.projekt.clone(), g.dienst));
    let gut = schub_anfrage(
        "127.0.0.1",
        P1,
        &[(NULL, NEU, "refs/heads/feature/ABC-12-anmeldung")],
    );
    // G4: only the git protocol, only the listed projects
    for (m, p, art) in [
        ("GET", "/api/v4/projects", None),
        ("GET", "/api/v4/user?private_token=x", None),
        ("GET", "/gruppe/repo.git/info/refs", None),
        (
            "GET",
            "/gruppe/repo.git/info/refs?service=git-upload-archive",
            None,
        ),
        (
            "GET",
            "/gruppe/andere.git/info/refs?service=git-upload-pack",
            None,
        ),
        (
            "GET",
            "/gruppe/repo.git/../x/info/refs?service=git-upload-pack",
            None,
        ),
        (
            "GET",
            "/gruppe/%72epo.git/info/refs?service=git-upload-pack",
            None,
        ),
        (
            "GET",
            "//gruppe/repo.git/info/refs?service=git-upload-pack",
            None,
        ),
        ("POST", "/gruppe/repo.git/git-upload-pack", None),
        ("POST", "/gruppe/repo.git/git-upload-pack", Some(SCHIEBEN)),
        ("POST", "/gruppe/repo.git/git-upload-pack?x=1", Some(HOLEN)),
        ("PUT", "/gruppe/repo.git/git-receive-pack", Some(SCHIEBEN)),
        ("GET", "/gruppe/repo.git/HEAD", None),
    ] {
        let a = anfrage(m, p, "127.0.0.1", Some(&basic(P1)), art, b"0000");
        assert_eq!(ok(&a), Err(Code::PfadVerboten), "{m} {p}");
    }
    // G5: protected, delete, tags, outside the model
    for (befehl, code) in [
        ((NEU, NEU, "refs/heads/master"), Code::ZweigGesperrt),
        ((NEU, NEU, "refs/heads/develop"), Code::ZweigGesperrt),
        (
            (NEU, NULL, "refs/heads/feature/ABC-12-anmeldung"),
            Code::ZweigGesperrt,
        ),
        ((NULL, NEU, "refs/tags/v1"), Code::ZweigGesperrt),
        ((NULL, NEU, "refs/for/master"), Code::ZweigGesperrt),
        ((NULL, NEU, "refs/heads/feature/a/b"), Code::ZweigForm),
        ((NULL, NEU, "refs/heads/hotfix/ABC-1-a"), Code::ZweigForm),
        ((NULL, NEU, "refs/heads/release/2026.12"), Code::ZweigForm),
        ((NULL, NEU, "refs/heads/main"), Code::ZweigForm),
    ] {
        let a = schub_anfrage(
            "127.0.0.1",
            P1,
            &[(NULL, NEU, "refs/heads/feature/ABC-1-a"), befehl],
        );
        assert_eq!(ok(&a), Err(code), "{befehl:?}");
    }
    // develop is free at the target zwei (no protected branch there), but the model still holds
    let zwei = schub_anfrage("localhost", P2, &[(NEU, NEU, "refs/heads/develop")]);
    assert_eq!(ok(&zwei).map(|g| g.0), Ok("zwei".to_owned()));
    // the switch of the project: a ticket key in the name of a feature branch only where the target demands it
    let ohne_key = [(NULL, NEU, "refs/heads/feature/anmeldung")];
    assert_eq!(
        ok(&schub_anfrage("127.0.0.1", P1, &ohne_key)).map(|g| g.2),
        Ok(Dienst::Schieben)
    );
    assert_eq!(
        ok(&schub_anfrage("localhost", P2, &ohne_key)),
        Err(Code::ZweigForm)
    );
    let mit_key = [(NULL, NEU, "refs/heads/feature/ABC-12-anmeldung")];
    assert_eq!(
        pruefen(&k, &schub_anfrage("localhost", P2, &mit_key)).map(|g| g.repo_id),
        Ok("102")
    );
    // G1: a compressed body of a push
    let mut gz = gut.clone();
    gz.kopf
        .push(("content-encoding".to_owned(), "gzip".to_owned()));
    assert_eq!(ok(&gz), Err(Code::AnfrageForm));
}

#[test]
fn befehle_lesen() {
    let mut b = pkt(&format!("shallow {NEU}\n"));
    b.extend(schub(&[
        (NULL, NEU, "refs/heads/a"),
        (NEU, NULL, "refs/heads/b"),
    ]));
    let u = befehle(&b).expect("commands");
    assert_eq!(u.len(), 2);
    assert_eq!(u[0].r#ref, "refs/heads/a");
    assert_eq!(u[1].neu, NULL);
    let lang = "2".repeat(64);
    let null64 = "0".repeat(64);
    assert!(befehle(&schub(&[(null64.as_str(), lang.as_str(), "refs/heads/a")])).is_ok());
    for schlecht in [
        b"0000".to_vec(),
        b"00".to_vec(),
        b"zz00".to_vec(),
        b"0003".to_vec(),
        b"+fff".to_vec(),
        pkt("push-cert\0report-status\n"),
        schub(&[(NULL, "12", "refs/heads/a")]),
        schub(&[(NULL, lang.as_str(), "refs/heads/a")]),
        schub(&[(NULL, NEU, "")]),
        pkt(&format!("{NULL} {NEU} refs/heads/a")),
    ] {
        assert_eq!(befehle(&schlecht), Err(Code::AnfrageForm), "{schlecht:?}");
    }
}

/// A stream of a test: what the session sends, and what the holder writes back.
struct Probe {
    ein: Cursor<Vec<u8>>,
    aus: Vec<u8>,
}

impl Read for Probe {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.ein.read(b)
    }
}

impl Write for Probe {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.aus.write(b)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn lesen(roh: &[u8]) -> (Result<Anfrage, Code>, Vec<u8>) {
    let mut p = Probe {
        ein: Cursor::new(roh.to_vec()),
        aus: Vec::new(),
    };
    let a = anfrage_lesen(&mut p);
    (a, p.aus)
}

#[test]
fn anfrage_lesen_form() {
    let (a, aus) = lesen(b"POST /g/r.git/git-upload-pack HTTP/1.1\r\nHost: 127.0.0.1:4711\r\nContent-Length: 4\r\nX-A: b \r\n\r\n0000");
    let a = a.expect("request");
    assert_eq!(
        (a.methode.as_str(), a.host.as_str(), a.koerper.as_slice()),
        ("POST", "127.0.0.1", &b"0000"[..])
    );
    assert_eq!(a.wert("x-a"), Some("b"));
    assert_eq!(aus, b"");
    let (a, aus) = lesen(b"POST /x HTTP/1.1\r\nhost: [::1]:9\r\ntransfer-encoding: chunked\r\nexpect: 100-continue\r\n\r\n4;e=1\r\nabcd\r\n2\r\nef\r\n0\r\nx-t: 1\r\n\r\n");
    let a = a.expect("chunked");
    assert_eq!(
        (a.host.as_str(), a.koerper.as_slice()),
        ("::1", &b"abcdef"[..])
    );
    assert_eq!(aus, b"HTTP/1.1 100 Continue\r\n\r\n");
    let (a, _) = lesen(b"GET /x HTTP/1.1\r\nHost: GIT.example.invalid\r\n\r\n");
    assert_eq!(a.map(|a| a.host), Ok("git.example.invalid".to_owned()));
    for schlecht in [
        &b"GET /x HTTP/1.1\r\n\r\n"[..],
        b"GET /x HTTP/1.1\r\nhost: a\r\nhost: b\r\n\r\n",
        b"POST /x HTTP/1.1\r\nhost: a\r\ncontent-length: 1\r\ntransfer-encoding: chunked\r\n\r\n",
        b"POST /x HTTP/1.1\r\nhost: a\r\ntransfer-encoding: gzip\r\n\r\n",
        b"POST /x HTTP/1.1\r\nhost: a\r\ncontent-length: 9\r\n\r\nzu kurz",
        b"POST /x HTTP/1.1\r\nhost: a\r\ncontent-length: -1\r\n\r\n",
        b"POST /x HTTP/1.1\r\nhost: a\r\ntransfer-encoding: chunked\r\n\r\nzz\r\n",
        b"GET x HTTP/1.1\r\nhost: a\r\n\r\n",
        b"GET /x HTTP/2\r\nhost: a\r\n\r\n",
        b"GET /x HTTP/1.1\r\nhost a\r\n\r\n",
        b"GET /x HTTP/1.1\r\nhost: a",
    ] {
        assert_eq!(
            lesen(schlecht).0,
            Err(Code::AnfrageForm),
            "{}",
            String::from_utf8_lossy(schlecht)
        );
    }
    let mut gross = b"GET /x HTTP/1.1\r\nhost: a\r\nx: ".to_vec();
    gross.extend(vec![b'a'; super::KOPF_MAX + 1]);
    assert_eq!(lesen(&gross).0, Err(Code::AnfrageForm));
}

/// Approvals of a test: push approvals `fg-<n>` for (`repo_id`, `ref`, `alt`, `neu`), matched with [`zuordnen`]; each is
/// used once.
struct Liste(Mutex<Vec<Bindung>>);

impl Freigaben for Liste {
    fn einloesen(
        &self,
        repo_id: &str,
        aktualisierungen: &[Aktualisierung],
        verweise: &[(Art, String)],
    ) -> bool {
        let mut l = self.0.lock().expect("lock");
        let Some(mut genutzt) = zuordnen(&l, repo_id, aktualisierungen, verweise) else {
            return false;
        };
        genutzt.sort_unstable();
        for i in genutzt.into_iter().rev() {
            l.remove(i);
        }
        true
    }
}

fn bindung(n: usize, (repo_id, r, alt, neu): (&str, &str, &str, &str)) -> Bindung {
    Bindung {
        kennung: format!("fg-{n}"),
        art: Art::Push,
        repo_id: repo_id.to_owned(),
        r#ref: r.to_owned(),
        alt: alt.to_owned(),
        neu: neu.to_owned(),
    }
}

fn liste(eintraege: &[(&str, &str, &str, &str)]) -> Liste {
    Liste(Mutex::new(
        eintraege
            .iter()
            .enumerate()
            .map(|(n, e)| bindung(n + 1, *e))
            .collect(),
    ))
}

fn werte() -> BTreeMap<String, Geheim> {
    let mut w = BTreeMap::new();
    w.insert("anmeldung.git-eins".to_owned(), Geheim::neu(WERT.to_vec()));
    w
}

/// A stand-in target: takes one request (head and `content-length` body), answers `antwort`, gives the request back.
fn attrappe(antwort: Vec<u8>) -> (u16, thread::JoinHandle<Vec<u8>>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let h = thread::spawn(move || {
        let (mut s, _) = l.accept().expect("accept");
        let mut b = Vec::new();
        let mut puf = [0u8; 4096];
        loop {
            let n = s.read(&mut puf).expect("read");
            b.extend_from_slice(&puf[..n]);
            if let Some(p) = b.windows(4).position(|f| f == b"\r\n\r\n") {
                let kopf = String::from_utf8_lossy(&b[..p]).to_ascii_lowercase();
                let laenge: usize = kopf
                    .lines()
                    .find_map(|z| z.strip_prefix("content-length: "))
                    .map_or(0, |w| w.trim().parse().expect("length"));
                while b.len() < p + 4 + laenge {
                    let n = s.read(&mut puf).expect("read body");
                    assert!(n > 0, "body ends early");
                    b.extend_from_slice(&puf[..n]);
                }
                break;
            }
            assert!(n > 0, "head ends early");
        }
        s.write_all(&antwort).expect("answer");
        b
    });
    (port, h)
}

/// A listener that nobody serves; afterwards [`nichts_angekommen`] proves no connection reached it.
fn stumm() -> (u16, TcpListener) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    (l.local_addr().expect("addr").port(), l)
}

fn nichts_angekommen(l: &TcpListener) {
    l.set_nonblocking(true).expect("nonblocking");
    assert_eq!(
        l.accept().map(|_| ()).map_err(|e| e.kind()),
        Err(io::ErrorKind::WouldBlock)
    );
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn ohne_schluessel_und_ohne_freigabe_erreicht_nichts_das_ziel() {
    let (port, l) = stumm();
    let k = konfig(port);
    let leer = BTreeMap::new();
    let w = werte();
    let keine = liste(&[]);
    let a = schub_anfrage_mit(
        "127.0.0.1",
        P1,
        &[(NULL, NEU, "refs/heads/feature/ABC-12-anmeldung")],
        &["wb-freigabe=fg-1"],
    );
    let mut aus = Vec::new();
    let b = bearbeiten(
        &Halterteil {
            konfig: &k,
            werte: &leer,
            sperre: None,
            freigaben: &keine,
        },
        &a,
        &mut Http(&mut aus),
    );
    assert_eq!((b.code, b.status), (Some(Code::KeinSchluessel), 403));
    let mut aus = Vec::new();
    let b = bearbeiten(
        &Halterteil {
            konfig: &k,
            werte: &w,
            sperre: None,
            freigaben: &keine,
        },
        &a,
        &mut Http(&mut aus),
    );
    assert_eq!(
        (b.code, b.ziel.as_deref()),
        (Some(Code::PushOhneFreigabe), Some("eins"))
    );
    let t = text(&aus);
    assert!(t.starts_with("HTTP/1.1 403 Forbidden\r\n"), "{t}");
    assert!(
        t.contains("x-werkbank-code: git.push_ohne_freigabe\r\n"),
        "{t}"
    );
    // an approval for another id, branch or project does not fit
    let andere = liste(&[
        (
            "101",
            "refs/heads/feature/ABC-12-anmeldung",
            NULL,
            "2222222222222222222222222222222222222222",
        ),
        ("101", "refs/heads/feature/ABC-13-anmeldung", NULL, NEU),
        ("101", "refs/heads/feature/ABC-12-anmeldung", NEU, NEU),
        ("102", "refs/heads/feature/ABC-12-anmeldung", NULL, NEU),
        ("101", "feature/ABC-12-anmeldung", NULL, NEU),
    ]);
    for n in 1..=5 {
        let o = format!("wb-freigabe=fg-{n}");
        let a = schub_anfrage_mit(
            "127.0.0.1",
            P1,
            &[(NULL, NEU, "refs/heads/feature/ABC-12-anmeldung")],
            &[&o],
        );
        let b = bearbeiten(
            &Halterteil {
                konfig: &k,
                werte: &w,
                sperre: None,
                freigaben: &andere,
            },
            &a,
            &mut Http(&mut Vec::new()),
        );
        assert_eq!(b.code, Some(Code::PushOhneFreigabe), "fg-{n}");
    }
    assert_eq!(andere.0.lock().expect("lock").len(), 5);
    // the challenge without authorization
    let ohne = anfrage(
        "GET",
        "/gruppe/repo.git/info/refs?service=git-upload-pack",
        "127.0.0.1",
        None,
        None,
        b"",
    );
    let mut aus = Vec::new();
    let b = bearbeiten(
        &Halterteil {
            konfig: &k,
            werte: &w,
            sperre: None,
            freigaben: &keine,
        },
        &ohne,
        &mut Http(&mut aus),
    );
    assert_eq!(b.status, 401);
    assert!(text(&aus).contains("www-authenticate: Basic realm=\"werkbank\"\r\n"));
    nichts_angekommen(&l);
}

#[test]
fn freigegebener_schub_mit_wert_und_einmal() {
    let antwort = b"HTTP/1.1 200 OK\r\ncontent-type: application/x-git-receive-pack-result\r\nset-cookie: s=1\r\nwww-authenticate: Basic realm=x\r\ncontent-length: 8\r\n\r\n0000done".to_vec();
    let (port, h) = attrappe(antwort);
    let k = konfig(port);
    let w = werte();
    let frei = liste(&[("101", "refs/heads/feature/ABC-12-anmeldung", NULL, NEU)]);
    let a = schub_anfrage_mit(
        "127.0.0.1",
        P1,
        &[(NULL, NEU, "refs/heads/feature/ABC-12-anmeldung")],
        &["wb-freigabe=fg-1"],
    );
    let mut aus = Vec::new();
    let b = bearbeiten(
        &Halterteil {
            konfig: &k,
            werte: &w,
            sperre: None,
            freigaben: &frei,
        },
        &a,
        &mut Http(&mut aus),
    );
    assert_eq!((b.code, b.status), (None, 200));
    let gesehen = text(&h.join().expect("stand-in"));
    let erwartet = format!(
        "authorization: Basic {}\r\n",
        b64::kodieren(b"oauth2:synth-wert-4f1c8a2e9d7b")
    );
    assert!(gesehen.contains(&erwartet), "{gesehen}");
    assert!(!gesehen.contains(P1), "{gesehen}");
    assert!(gesehen.starts_with("POST /gruppe/repo.git/git-receive-pack HTTP/1.1\r\n"));
    assert!(gesehen.contains("accept-encoding: identity\r\n"));
    assert!(
        gesehen.contains("wb-freigabe=fg-1"),
        "the option goes on to the gate"
    );
    let t = text(&aus);
    assert!(t.starts_with("HTTP/1.1 200 OK\r\n"), "{t}");
    assert!(t.ends_with("8\r\n0000done\r\n0\r\n\r\n"), "{t}");
    assert!(
        !t.contains("set-cookie") && !t.contains("www-authenticate"),
        "{t}"
    );
    // used once
    let (port2, l2) = stumm();
    let k2 = konfig(port2);
    let b = bearbeiten(
        &Halterteil {
            konfig: &k2,
            werte: &w,
            sperre: None,
            freigaben: &frei,
        },
        &a,
        &mut Http(&mut Vec::new()),
    );
    assert_eq!(b.code, Some(Code::PushOhneFreigabe));
    nichts_angekommen(&l2);
}

#[test]
fn leck_im_kopf_und_koerper() {
    let w = werte();
    let keine = liste(&[]);
    let werbung = anfrage(
        "GET",
        "/gruppe/repo.git/info/refs?service=git-upload-pack",
        "127.0.0.1",
        Some(&basic(P1)),
        None,
        b"",
    );
    // the value in a head of the answer: 502, nothing of the answer goes out
    let (port, h) = attrappe(
        b"HTTP/1.1 200 OK\r\nx-echo: synth-wert-4f1c8a2e9d7b\r\ncontent-length: 2\r\n\r\nok"
            .to_vec(),
    );
    let k = konfig(port);
    let mut aus = Vec::new();
    let b = bearbeiten(
        &Halterteil {
            konfig: &k,
            werte: &w,
            sperre: None,
            freigaben: &keine,
        },
        &werbung,
        &mut Http(&mut aus),
    );
    h.join().expect("stand-in");
    assert_eq!(b.code, Some(Code::LeckGesperrt));
    let t = text(&aus);
    assert!(
        t.starts_with("HTTP/1.1 502 Bad Gateway\r\n") && !t.contains("synth-wert"),
        "{t}"
    );
    // the value in Base64 in the body: the answer breaks off without the form and without the last chunk
    let form = b64::kodieren(b"xyoauth2:synth-wert-4f1c8a2e9d7b");
    let koerper = format!("{}{form}{}", "a".repeat(5000), "b".repeat(5000));
    let (port, h) = attrappe(
        format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{koerper}",
            koerper.len()
        )
        .into_bytes(),
    );
    let k = konfig(port);
    let mut aus = Vec::new();
    let b = bearbeiten(
        &Halterteil {
            konfig: &k,
            werte: &w,
            sperre: None,
            freigaben: &keine,
        },
        &werbung,
        &mut Http(&mut aus),
    );
    h.join().expect("stand-in");
    assert_eq!(b.code, Some(Code::LeckGesperrt));
    let t = text(&aus);
    assert!(
        !t.contains(&form[4..20]) && !t.ends_with("0\r\n\r\n"),
        "{t}"
    );
    // a compressed answer
    let (port, h) = attrappe(
        b"HTTP/1.1 200 OK\r\ncontent-encoding: gzip\r\ncontent-length: 2\r\n\r\nok".to_vec(),
    );
    let k = konfig(port);
    let b = bearbeiten(
        &Halterteil {
            konfig: &k,
            werte: &w,
            sperre: None,
            freigaben: &keine,
        },
        &werbung,
        &mut Http(&mut Vec::new()),
    );
    h.join().expect("stand-in");
    assert_eq!(b.code, Some(Code::ZielKomprimiert));
    // a target that is not there
    let (port, l) = stumm();
    drop(l);
    let k = konfig(port);
    let b = bearbeiten(
        &Halterteil {
            konfig: &k,
            werte: &w,
            sperre: None,
            freigaben: &keine,
        },
        &werbung,
        &mut Http(&mut Vec::new()),
    );
    assert_eq!(b.code, Some(Code::ZielFehler));
}

#[test]
fn bericht_ohne_wert() {
    let a = anfrage(
        "GET",
        "/gruppe/repo.git/info/refs?service=git-upload-pack",
        "127.0.0.1",
        Some(&basic(P1)),
        None,
        b"",
    );
    let b = super::Bericht {
        code: Some(Code::PfadVerboten),
        status: 403,
        ziel: Some("eins".to_owned()),
    };
    assert_eq!(
        b.zeile(Some(&a)),
        "git git.pfad_verboten 403 eins GET /gruppe/repo.git/info/refs?service=git-upload-pack"
    );
    assert_eq!(
        super::Bericht {
            code: None,
            status: 200,
            ziel: None
        }
        .zeile(None),
        "git git.gesendet 200 - - -"
    );
}

#[test]
fn werbung_refs_lesen() {
    let mut b = pkt("# service=git-receive-pack\n");
    b.extend_from_slice(b"0000");
    b.extend(pkt(&format!(
        "{NEU} refs/heads/develop\0report-status delete-refs\n"
    )));
    b.extend(pkt(&format!("{NEU} refs/heads/release/1.2.0\n")));
    b.extend_from_slice(b"0000");
    assert_eq!(
        super::werbung_refs(&b),
        Ok(vec![
            "refs/heads/develop".to_owned(),
            "refs/heads/release/1.2.0".to_owned()
        ])
    );
    let leer = pkt(&format!("{NULL} capabilities^{{}}\0report-status\n"));
    assert_eq!(super::werbung_refs(&leer), Ok(vec![]));
    for schlecht in [&b"zz00"[..], b"0003", b"0010kurz"] {
        assert_eq!(super::werbung_refs(schlecht), Err(Code::ZielFehler));
    }
}

#[test]
fn push_optionen_und_verweise() {
    let u = [(NULL, NEU, "refs/heads/feature/ABC-12-anmeldung")];
    let mit = schub_mit(
        &u,
        &["wb-freigabe=fg-1", "wb-jira-freigabe=fg-j-2", "anderes=1"],
    );
    let o = push_optionen(&mit).expect("options");
    assert_eq!(
        o,
        ["wb-freigabe=fg-1", "wb-jira-freigabe=fg-j-2", "anderes=1"]
    );
    assert_eq!(
        verweise(&o),
        Some(vec![
            (Art::Push, "fg-1".to_owned()),
            (Art::Jira, "fg-j-2".to_owned())
        ])
    );
    // without the capability `push-options` the bytes after the flush are the pack, no option
    assert_eq!(push_optionen(&schub(&u)), Ok(Vec::new()));
    // a delete has no pack
    let mut loeschen = pkt(&format!(
        "{NEU} {NULL} refs/heads/feature/x\0report-status push-options\n"
    ));
    loeschen.extend_from_slice(b"0000");
    loeschen.extend(pkt("wb-freigabe=fg-3"));
    loeschen.extend_from_slice(b"0000");
    assert_eq!(
        push_optionen(&loeschen),
        Ok(vec!["wb-freigabe=fg-3".to_owned()])
    );
    assert_eq!(push_optionen(b"00"), Err(Code::AnfrageForm));
    assert_eq!(push_optionen(b"zzzz"), Err(Code::AnfrageForm));
    assert_eq!(push_optionen(b"0003"), Err(Code::AnfrageForm));
    for falsch in [
        &["wb-freigabe=../fg-1"][..],
        &["wb-freigabe=fg-"],
        &["wb-freigabe=fg-A"],
        &["wb-freigabe={\"kennung\":\"fg-1\"}"],
        &["wb-freigabe=fg-1", "wb-jira-freigabe=fg-1"],
        &["wb-freigabe=fg-1", "wb-freigabe=fg-1"],
    ] {
        let o: Vec<String> = falsch.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(verweise(&o), None, "{falsch:?}");
    }
    assert!(kennung_form(&format!("fg-{}", "a".repeat(60))));
    assert!(!kennung_form(&format!("fg-{}", "a".repeat(61))));
}

#[test]
fn zuordnen_bindet_art_repo_und_aenderung() {
    let r = "refs/heads/feature/ABC-12-anmeldung";
    let mut jira = bindung(2, ("101", r, NULL, NEU));
    jira.art = Art::Jira;
    let b = [bindung(1, ("101", r, NULL, NEU)), jira];
    let u = befehle(&schub(&[(NULL, NEU, r)])).expect("commands");
    let push = (Art::Push, "fg-1".to_owned());
    let j = (Art::Jira, "fg-2".to_owned());
    assert_eq!(
        zuordnen(&b, "101", &u, std::slice::from_ref(&push)),
        Some(vec![0])
    );
    assert_eq!(
        zuordnen(&b, "101", &u, &[push.clone(), j.clone()]),
        Some(vec![0, 1])
    );
    // nothing named, only Jira, kinds swapped, another repository, an unknown id
    assert_eq!(zuordnen(&b, "101", &u, &[]), None);
    assert_eq!(zuordnen(&b, "101", &u, &[j]), None);
    assert_eq!(
        zuordnen(&b, "101", &u, &[(Art::Jira, "fg-1".to_owned())]),
        None
    );
    assert_eq!(zuordnen(&b, "102", &u, std::slice::from_ref(&push)), None);
    assert_eq!(
        zuordnen(&b, "101", &u, &[(Art::Push, "fg-9".to_owned())]),
        None
    );
    // every ref of the push needs its own push approval; two of one kind for one ref are refused
    let r2 = "refs/heads/feature/ABC-13-zwei";
    let zwei = befehle(&schub(&[(NULL, NEU, r), (NULL, NEU, r2)])).expect("commands");
    assert_eq!(
        zuordnen(&b, "101", &zwei, std::slice::from_ref(&push)),
        None
    );
    let b2 = [
        b[0].clone(),
        bindung(3, ("101", r2, NULL, NEU)),
        bindung(4, ("101", r, NULL, NEU)),
    ];
    let beide = [push.clone(), (Art::Push, "fg-3".to_owned())];
    assert_eq!(zuordnen(&b2, "101", &zwei, &beide), Some(vec![0, 1]));
    assert_eq!(
        zuordnen(&b2, "101", &u, &[push, (Art::Push, "fg-4".to_owned())]),
        None
    );
    assert_eq!(Art::aus_text(Art::Jira.text()), Some(Art::Jira));
    assert_eq!(Art::aus_text("Push"), None);
}

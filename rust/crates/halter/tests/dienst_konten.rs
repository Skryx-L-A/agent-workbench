//! The own query on a disk that keeps a list per account (the disk of Windows, `Speicher::je_konto`), on every system with a
//! stand-in of the disk: one look asks once for each account of `konten`, with the token of that account, and the list of each
//! account lies under its own key.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use halter::dienst::Dienst;
use halter::geheim::Geheim;
use halter::konfig::{self, Plattform};
use halter::speicher::{Abgelehnt, Gehalten, Speicher};
use serde_json::json;

const SID_A: &str = "S-1-5-21-1000-1000-1000-1001";
const SID_B: &str = "S-1-5-21-1000-1000-1000-1002";
const TOKEN_A: &str = "hgx1-wert-des-kontos-a-0001";
const TOKEN_B: &str = "hgx1-wert-des-kontos-b-0002";
const ANDERES_A: &str = "hgx1-anderer-wert-von-a-0003";
const ANDERES_B: &str = "hgx1-anderer-wert-von-b-0004";

fn uhr() -> i64 {
    1_795_000_000_000
}

/// The lists of the disk by account and name.
type Listen = Arc<Mutex<BTreeMap<(Option<String>, String), Vec<u8>>>>;

/// A disk in memory: the secrets with their accounts in the given order, and the lists by account and name.
struct Konten {
    geheimnisse: Vec<(String, Option<String>, String)>,
    listen: Listen,
}

impl Speicher for Konten {
    fn alle(&self) -> Vec<Gehalten> {
        self.geheimnisse
            .iter()
            .map(|(name, konto, wert)| Gehalten {
                name: name.clone(),
                konto: konto.clone(),
                wert: Geheim::neu(wert.as_bytes().to_vec()),
            })
            .collect()
    }
    fn je_konto(&self) -> bool {
        true
    }
    fn nimmt_uebergabe(&self) -> bool {
        false
    }
    fn uebergeben(&self, _konto: &str, _name: &str, _wert: &[u8]) -> Result<(), Abgelehnt> {
        Err(Abgelehnt)
    }
    fn kette_vorbereiten(&self, _ordner: &Path, _zeit_ms: i64) {}
    fn liste_ordner(&self) -> Option<PathBuf> {
        None
    }
    fn liste_schreiben(
        &self,
        konto: Option<&str>,
        name: &str,
        inhalt: &[u8],
    ) -> Result<(), &'static str> {
        self.listen
            .lock()
            .expect("lock")
            .insert((konto.map(str::to_owned), name.to_owned()), inhalt.to_vec());
        Ok(())
    }
    fn liste_lesen(&self, konto: Option<&str>, name: &str) -> Option<Vec<u8>> {
        self.listen
            .lock()
            .expect("lock")
            .get(&(konto.map(str::to_owned), name.to_owned()))
            .cloned()
    }
    fn liste_entfernen(&self, konto: Option<&str>, name: &str) -> bool {
        self.listen
            .lock()
            .expect("lock")
            .remove(&(konto.map(str::to_owned), name.to_owned()));
        true
    }
}

/// A target on the loopback that answers `n` requests with `{}` and keeps each request.
fn ziel(n: usize) -> (u16, Arc<Mutex<Vec<String>>>) {
    let hoerer = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = hoerer.local_addr().expect("addr").port();
    let anfragen = Arc::new(Mutex::new(Vec::new()));
    let kopie = Arc::clone(&anfragen);
    std::thread::spawn(move || {
        for _ in 0..n {
            let Ok((mut strom, _)) = hoerer.accept() else {
                return;
            };
            strom
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("limit");
            let mut gelesen = Vec::new();
            let mut puffer = [0u8; 1024];
            while !gelesen.windows(4).any(|f| f == b"\r\n\r\n") {
                match strom.read(&mut puffer) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => gelesen.extend_from_slice(&puffer[..n]),
                }
            }
            kopie
                .lock()
                .expect("lock")
                .push(String::from_utf8_lossy(&gelesen).into_owned());
            let _ = strom.write_all(
                b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
            );
            let _ = strom.shutdown(std::net::Shutdown::Write);
        }
    });
    (port, anfragen)
}

fn dienst(port: u16, speicher: Konten) -> Dienst {
    let k = json!({"fassung": 1,
        "konten": {SID_A: {"person": null}, SID_B: {"person": null}},
        "rollen": {},
        "ziele": {"copilot": {"host": "127.0.0.1", "port": port, "tls": false, "praefix": "", "kopf": "authorization",
            "vorsatz": "Bearer ", "schluessel": "anmeldung.copilot", "pfade": ["GET /models"]}},
        "server": {}, "kids": {}});
    let konfig = konfig::lesen_als(k.to_string().as_bytes(), Plattform::Windows).expect("konfig");
    let kette = std::env::temp_dir().join(format!("halter-konten-{}", std::process::id()));
    Dienst::mit_speicher(konfig, Box::new(speicher), uhr(), kette, uhr)
}

/// One look with two accounts: one query for each, in the order of the accounts, each with the token of its own account (secrets
/// of another name and of the other account stand before it in the disk), and the list of each account under its own key.
#[test]
fn eine_abfrage_je_konto_mit_dem_token_des_kontos() {
    let (port, anfragen) = ziel(2);
    let listen = Arc::new(Mutex::new(BTreeMap::new()));
    let geheimnis = |name: &str, konto: &str, wert: &str| {
        (name.to_owned(), Some(konto.to_owned()), wert.to_owned())
    };
    let speicher = Konten {
        geheimnisse: vec![
            geheimnis("anmeldung.alt", SID_A, ANDERES_A),
            geheimnis("anmeldung.copilot", SID_B, TOKEN_B),
            geheimnis("anmeldung.alt", SID_B, ANDERES_B),
            geheimnis("anmeldung.copilot", SID_A, TOKEN_A),
        ],
        listen: Arc::clone(&listen),
    };
    let dienst = dienst(port, speicher);
    let zeilen = dienst.eigenabfrage();
    assert_eq!(zeilen.len(), 2, "{zeilen:?}");
    let anfragen = anfragen.lock().expect("lock").clone();
    assert_eq!(anfragen.len(), 2, "{anfragen:?}");
    for (anfrage, token, fremd) in [
        (&anfragen[0], TOKEN_A, TOKEN_B),
        (&anfragen[1], TOKEN_B, TOKEN_A),
    ] {
        assert!(anfrage.starts_with("GET /models HTTP/1.1\r\n"), "{anfrage}");
        assert!(
            anfrage.contains(&format!("authorization: Bearer {token}\r\n")),
            "{anfrage}"
        );
        assert!(!anfrage.contains(fremd), "{anfrage}");
    }
    assert!(
        !anfragen
            .iter()
            .any(|a| a.contains(ANDERES_A) || a.contains(ANDERES_B)),
        "a secret of another name was a token"
    );
    let gehalten = listen.lock().expect("lock");
    let konten: Vec<Option<&str>> = gehalten.keys().map(|(k, _)| k.as_deref()).collect();
    assert_eq!(konten, [Some(SID_A), Some(SID_B)], "one list per account");
    let namen: Vec<&String> = gehalten.keys().map(|(_, n)| n).collect();
    assert_eq!(namen[0], namen[1], "the same file name under both accounts");
}

/// A ticket for the pseudonym `PERSON_A` of the server `tickets` (the digest binds the arguments of [`mcp_aufruf`]).
#[cfg(unix)]
const SCHEIN: &str = r#"{"daten":{"ablauf":1795000030000,"anfrage":"mf_0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d","art":"mcp-schein","ausgestellt":1794999990000,"digest":"ffc2016a50770971ab9be5aac167e9165ac7a0a189d6e5f7c9fac57af4acb258","einmal":"5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e","fassung":1,"kid":"stelle-mcp-1","lauf":"l-beispiel"},"signatur":"G7BKnSp/7wiP0ydW6cycjMf96T3EtW05zH1Rs8wexOQiD5QO1LdIuk31jKXY/pWMRyj4bat0H+907SiaxUx9Cg=="}"#;
#[cfg(unix)]
const PERSON_A: &str = "ps_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
#[cfg(unix)]
const PERSON_B: &str = "ps_b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
#[cfg(unix)]
const START: i64 = 1_794_996_400_000;

/// The MCP call of the person `PERSON_A` as one line.
#[cfg(unix)]
fn mcp_aufruf() -> serde_json::Value {
    json!({"argumente": {"id": "t-1", "status": "erledigt"}, "fassung": 1, "id": 7, "lauf": "l-beispiel",
        "op": "mcp.aufruf", "person": PERSON_A,
        "schein": serde_json::from_str::<serde_json::Value>(SCHEIN).expect("ticket"),
        "server": "tickets", "vorschau_sha256": "c3".repeat(32), "werkzeug": "update"})
}

/// The token of an MCP call is the secret of the server by its name and the person of the account that holds it: with the same
/// name held by a second account of another person after it, the call of the first person still carries the token of its own.
#[cfg(unix)]
#[test]
fn mcp_token_der_person_unter_zwei_konten() {
    use halter::pruefung::{Aufrufer, Rolle};
    use std::os::unix::net::UnixStream;

    let (port, anfragen) = ziel(1);
    let speicher = Konten {
        geheimnisse: vec![
            (
                "mcp.tickets".to_owned(),
                Some(SID_A.to_owned()),
                TOKEN_A.to_owned(),
            ),
            (
                "mcp.tickets".to_owned(),
                Some(SID_B.to_owned()),
                TOKEN_B.to_owned(),
            ),
        ],
        listen: Arc::new(Mutex::new(BTreeMap::new())),
    };
    let k = json!({"fassung": 1,
        "konten": {SID_A: {"person": PERSON_A}, SID_B: {"person": PERSON_B}},
        "rollen": {},
        "ziele": {"copilot": {"host": "127.0.0.1", "port": port, "tls": false, "praefix": "", "kopf": "authorization",
            "vorsatz": "Bearer ", "schluessel": "anmeldung.copilot", "pfade": ["GET /models"]}},
        "server": {"tickets": {"host": "127.0.0.1", "port": port, "tls": false, "pfad": "/mcp", "kopf": "authorization",
            "vorsatz": "Bearer ", "schluessel": "mcp.tickets", "freigabe": true,
            "werkzeuge": {"update": "schreibend", "get": "lesend"}, "lokal": false}},
        "kids": {"stelle-mcp-1": "qvy5SgFhefK2a9hsceqk+MJ5evYpEJTTdGpqO3O85VY="}});
    let konfig = konfig::lesen_als(k.to_string().as_bytes(), Plattform::Windows).expect("konfig");
    let kette = std::env::temp_dir().join(format!("halter-konten-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&kette).expect("chain folder");
    let dienst = Dienst::mit_speicher(konfig, Box::new(speicher), START, kette, uhr);
    let aufrufer = Aufrufer {
        rolle: Some(Rolle::Hub),
        konto: SID_A.to_owned(),
        vertreter: false,
    };
    let (mut kunde, innen) = UnixStream::pair().expect("pair");
    kunde
        .set_read_timeout(Some(Duration::from_secs(20)))
        .expect("limit");
    let faden = std::thread::spawn(move || dienst.bedienen(innen, &aufrufer));
    kunde
        .write_all(format!("{}\n", mcp_aufruf()).as_bytes())
        .expect("send");
    // the server answers with lines until the answer; its end of the connection closes when the client does
    let mut antwort = Vec::new();
    let mut puffer = [0u8; 4096];
    while !String::from_utf8_lossy(&antwort).contains("\"art\":\"antwort\"")
        && !String::from_utf8_lossy(&antwort).contains("\"art\":\"ende\"")
    {
        match kunde.read(&mut puffer) {
            Ok(0) | Err(_) => break,
            Ok(n) => antwort.extend_from_slice(&puffer[..n]),
        }
    }
    drop(kunde);
    let ende = std::time::Instant::now() + Duration::from_secs(20);
    while !faden.is_finished() && std::time::Instant::now() < ende {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(faden.is_finished(), "the server ends with the connection");
    faden.join().expect("server");
    let anfragen = anfragen.lock().expect("lock").clone();
    assert_eq!(anfragen.len(), 1, "{anfragen:?}");
    assert!(
        anfragen[0].contains(&format!("authorization: Bearer {TOKEN_A}\r\n")),
        "{}",
        anfragen[0]
    );
    assert!(
        !anfragen[0].contains(TOKEN_B),
        "the token of the other person"
    );
}

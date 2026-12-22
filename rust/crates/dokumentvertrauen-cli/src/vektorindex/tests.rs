use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::*;
use crate::nachlauf::anwenden;

const FRIST: Duration = Duration::from_secs(3);

type Pruefung = Box<dyn FnOnce(&str, &str, Value) + Send>;
type Antwort = (u16, Value, Pruefung);

fn anfrage(strom: &mut TcpStream) -> (String, String, Value) {
    strom.set_read_timeout(Some(FRIST)).unwrap();
    strom.set_write_timeout(Some(FRIST)).unwrap();
    let mut r = BufReader::new(strom);
    let mut erste = String::new();
    r.read_line(&mut erste).unwrap();
    let mut kopf = String::new();
    let mut n = None;
    loop {
        let mut zeile = String::new();
        assert_ne!(r.read_line(&mut zeile).unwrap(), 0);
        if zeile == "\r\n" {
            break;
        }
        let zeile = zeile.to_ascii_lowercase();
        if let Some(s) = zeile.strip_prefix("content-length:") {
            n = Some(s.trim().parse().unwrap());
        }
        kopf.push_str(&zeile);
    }
    let mut body = vec![0; n.unwrap()];
    r.read_exact(&mut body).unwrap();
    (erste, kopf, serde_json::from_slice(&body).unwrap())
}

fn server(antworten: Vec<Antwort>) -> (Vektorindex, thread::JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let adresse = listener.local_addr().unwrap();
    let q = Vektorindex::neu(
        &format!("http://{adresse}/index/"),
        Some("synthetisch"),
        FRIST,
    )
    .unwrap();
    let ende = Instant::now() + FRIST;
    let lauf = thread::spawn(move || {
        for (status, antwort, pruefe) in antworten {
            let mut strom = loop {
                match listener.accept() {
                    // macOS hands the accepted socket the non-blocking mode of the listener, Linux does not: read it blocking on both.
                    Ok((strom, _)) => {
                        strom.set_nonblocking(false).unwrap();
                        break strom;
                    }
                    Err(f) if f.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < ende, "HTTP-Anfrage fehlt");
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(f) => panic!("{f}"),
                }
            };
            let (erste, kopf, body) = anfrage(&mut strom);
            pruefe(&erste, &kopf, body);
            let ausgabe = antwort.to_string();
            write!(strom, "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ausgabe}",
                ausgabe.len()).unwrap();
        }
    });
    (q, lauf)
}

fn ohne_pruefung() -> Pruefung {
    Box::new(|_, _, _| {})
}

struct Testordner(PathBuf);

impl Testordner {
    fn neu() -> Self {
        static ZAEHLER: AtomicU64 = AtomicU64::new(0);
        let anfang = std::env::temp_dir();
        loop {
            let pfad = anfang.join(format!(
                "dv-vektorindex-http-{}-{}",
                std::process::id(),
                ZAEHLER.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&pfad) {
                Ok(()) => return Self(pfad),
                Err(f) if f.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(f) => panic!("{f}"),
            }
        }
    }
}

impl Drop for Testordner {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn scroll_quellenfilter_paginierung_und_kodierung() {
    let (q, thread) = server(vec![
        (
            200,
            json!({"result":{"points":[{"id":1}],"next_page_offset":"weiter"}}),
            Box::new(|pfad, kopf, body| {
                assert_eq!(
                    pfad,
                    "POST /index/collections/%C3%BC%20%25/points/scroll HTTP/1.1\r\n"
                );
                assert!(kopf.contains("api-key: synthetisch\r\n"));
                assert!(kopf.contains("content-type: application/json\r\n"));
                assert_eq!(
                    body,
                    json!({"limit":256,"with_vector":false,"with_payload":true,
                 "filter":{"must":[{"key":"metadata.source","match":{"value":"a.md"}}]}})
                );
            }),
        ),
        (
            200,
            json!({"result":{"points":[{"id":2}],"next_page_offset":null}}),
            Box::new(|_, _, body| assert_eq!(body["offset"], "weiter")),
        ),
    ]);
    assert_eq!(
        q.punkte("ü %", Some("a.md")).unwrap(),
        vec![json!({"id":1}), json!({"id":2})]
    );
    thread.join().unwrap();
}

#[test]
fn scroll_404_nur_auf_erster_seite_und_schleifenabbruch() {
    let (q, thread) = server(vec![(
        404,
        json!({}),
        Box::new(|_, _, body| {
            assert_eq!(
                body["with_payload"],
                json!(["metadata.source", "metadata.file_hash", "metadata.sammlung"])
            );
            assert!(body.get("filter").is_none());
        }),
    )]);
    assert!(q.punkte("a", None).unwrap().is_empty());
    thread.join().unwrap();
    let weiter = json!({"result":{"points":[],"next_page_offset":5}});
    let (q, thread) = server(vec![
        (200, weiter.clone(), ohne_pruefung()),
        (404, json!({}), ohne_pruefung()),
    ]);
    assert_eq!(q.punkte("a", None).unwrap_err().0, "Vektorindex HTTP 404");
    thread.join().unwrap();
    let (q, thread) = server(vec![
        (200, weiter.clone(), ohne_pruefung()),
        (200, weiter, ohne_pruefung()),
    ]);
    assert_eq!(
        q.punkte("a", None).unwrap_err().0,
        "Wiederholter Seitenoffset des Vektorindex"
    );
    thread.join().unwrap();
}

fn plan() -> Vec<Aenderung> {
    vec![
        Aenderung {
            id: json!(1),
            alt_vorhanden: true,
            alt: Value::Null,
            neu: json!({"vertrauen":0.5}),
        },
        Aenderung {
            id: json!("07524807-0574-4874-8f89-9f1bc8f99113"),
            alt_vorhanden: false,
            alt: Value::Null,
            neu: json!({"vertrauen":0.7}),
        },
    ]
}

#[test]
fn sicherung_vor_batch_und_nur_verschachtelte_bewertung() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let tmp = Testordner::neu();
    let inbox = tmp.0.join("inbox");
    fs::create_dir(&inbox).unwrap();
    let ordner = tmp.0.clone();
    let (q, thread) = server(vec![(
        200,
        json!({"result":[{"status":"completed"},{"status":"completed"}]}),
        Box::new(move |pfad, _, body| {
            assert_eq!(
                pfad,
                "POST /index/collections/a/points/batch?wait=true HTTP/1.1\r\n"
            );
            assert_eq!(
                body,
                json!({"operations":plan().iter().map(|a| json!({
                "set_payload":{"key":"metadata","points":[a.id],"payload":{"bewertung":a.neu}}
            })).collect::<Vec<_>>()})
            );
            let datei = fs::read_dir(ordner)
                .unwrap()
                .map(Result::unwrap)
                .find(|e| e.file_type().unwrap().is_file())
                .unwrap()
                .path();
            #[cfg(unix)]
            assert_eq!(
                fs::metadata(&datei).unwrap().permissions().mode() & 0o777,
                0o600
            );
            let kopie: Value = serde_json::from_reader(fs::File::open(datei).unwrap()).unwrap();
            assert_eq!(
                kopie,
                json!({"collection":"a","aenderungen":plan().iter().map(|a| json!({
                "id":a.id,"alt_vorhanden":a.alt_vorhanden,"alt":a.alt,"neu":a.neu
            })).collect::<Vec<_>>()})
            );
        }),
    )]);
    assert!(
        anwenden(&q, "a", &plan(), &inbox, Some(&tmp.0), false)
            .unwrap()
            .unwrap()
            .is_file()
    );
    thread.join().unwrap();
}

#[test]
fn trocken_und_fehler_vor_sicherung_ohne_http() {
    let tmp = Testordner::neu();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let q = Vektorindex::neu(
        &format!("http://{}", listener.local_addr().unwrap()),
        None,
        FRIST,
    )
    .unwrap();
    assert!(
        anwenden(&q, "a", &plan(), &tmp.0, None, true)
            .unwrap()
            .is_none()
    );
    assert!(anwenden(&q, "a", &plan(), &tmp.0, None, false).is_err());
    assert!(anwenden(&q, "a", &plan(), &tmp.0, Some(&tmp.0), false).is_err());
    let mut doppelt = plan();
    doppelt.push(doppelt[0].clone());
    assert!(anwenden(&q, "a", &doppelt, &tmp.0, None, true).is_err());
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 0);
}

#[test]
fn fehlende_batch_bestaetigung_laesst_sicherung_bestehen() {
    let tmp = Testordner::neu();
    let inbox = tmp.0.join("inbox");
    fs::create_dir(&inbox).unwrap();
    let (q, thread) = server(vec![(
        200,
        json!({"result":[{"status":"completed"}]}),
        ohne_pruefung(),
    )]);
    assert_eq!(
        anwenden(&q, "a", &plan(), &inbox, Some(&tmp.0), false)
            .unwrap_err()
            .0,
        "Der Vektorindex hat die Payload-Änderungen nicht bestätigt"
    );
    thread.join().unwrap();
    assert_eq!(
        fs::read_dir(&tmp.0)
            .unwrap()
            .map(Result::unwrap)
            .filter(|e| e.path().is_file())
            .count(),
        1
    );
}

/// A server that takes one call, reads its request and sends `antwort` as it is.
fn roh_server(antwort: Vec<u8>) -> (Vektorindex, thread::JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let adresse = listener.local_addr().unwrap();
    let q = Vektorindex::neu(&format!("http://{adresse}"), Some("synthetisch"), FRIST).unwrap();
    let ende = Instant::now() + FRIST;
    let lauf = thread::spawn(move || {
        let mut strom = loop {
            match listener.accept() {
                // macOS hands the accepted socket the non-blocking mode of the listener, Linux does not: read it blocking on both.
                Ok((strom, _)) => {
                    strom.set_nonblocking(false).unwrap();
                    break strom;
                }
                Err(f) if f.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < ende, "HTTP-Anfrage fehlt");
                    thread::sleep(Duration::from_millis(5));
                }
                Err(f) => panic!("{f}"),
            }
        };
        let _ = anfrage(&mut strom);
        strom.write_all(&antwort).unwrap();
    });
    (q, lauf)
}

#[test]
fn schluessel_nur_ueber_https_oder_schleife() {
    let fehler = "Vektorindex-Schlüssel nur über https oder die Schleifenadresse";
    for url in [
        "http://index.example.org",
        "http://203.0.113.7",
        "http://localhost:6333",
    ] {
        assert_eq!(
            Vektorindex::neu(url, Some("k"), FRIST).err().unwrap().0,
            fehler,
            "{url}"
        );
        assert!(Vektorindex::neu(url, None, FRIST).is_ok(), "{url}");
        assert!(Vektorindex::neu(url, Some(""), FRIST).is_ok(), "{url}");
    }
    for url in [
        "https://index.example.org",
        "http://127.0.0.1:6333",
        "http://[::1]:6333",
        "https://[2001:db8::1]",
    ] {
        assert!(Vektorindex::neu(url, Some("k"), FRIST).is_ok(), "{url}");
    }
    assert_eq!(
        Vektorindex::neu("https://index.example.org", Some("a\r\nb"), FRIST)
            .err()
            .unwrap()
            .0,
        "Ungültiger Vektorindex-Schlüssel"
    );
    for url in [
        "https://u:p@index.example.org",
        "ftp://index.example.org",
        "index.example.org",
    ] {
        assert_eq!(
            Vektorindex::neu(url, None, FRIST).err().unwrap().0,
            "Ungültige Vektorindex-URL",
            "{url}"
        );
    }
}

#[test]
fn eine_weiterleitung_wird_nicht_verfolgt() {
    let ziel = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    ziel.set_nonblocking(true).unwrap();
    let antwort = format!(
        "HTTP/1.1 302 Found\r\nLocation: http://{}/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        ziel.local_addr().unwrap()
    );
    let (q, thread) = roh_server(antwort.into_bytes());
    assert_eq!(q.punkte("a", None).unwrap_err().0, "Vektorindex HTTP 302");
    thread.join().unwrap();
    assert_eq!(
        ziel.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn eine_zu_grosse_antwort_wird_abgelehnt() {
    let koerper =
        json!({"result": {"points": [{"id": "x".repeat(200)}], "next_page_offset": null}})
            .to_string();
    let antwort = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{koerper}",
        koerper.len()
    );
    let (q, thread) = roh_server(antwort.clone().into_bytes());
    let q = q.mit_antwortgrenze(100);
    assert_eq!(
        q.punkte("a", None).unwrap_err().0,
        "Vektorindex-Antwort: zu groß"
    );
    thread.join().unwrap();
    // below the limit the same answer is read
    let (q, thread) = roh_server(antwort.into_bytes());
    assert_eq!(q.punkte("a", None).unwrap().len(), 1);
    thread.join().unwrap();
}

#[test]
fn eine_antwort_in_stuecken_wird_gelesen() {
    let (teil1, teil2) = (
        r#"{"result":{"points":[{"id":1}],"#,
        r#""next_page_offset":null}}"#,
    );
    let antwort = format!(
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{teil1}\r\n{:x}\r\n{teil2}\r\n0\r\n\r\n",
        teil1.len(),
        teil2.len()
    );
    let (q, thread) = roh_server(antwort.into_bytes());
    assert_eq!(q.punkte("a", None).unwrap(), vec![json!({"id": 1})]);
    thread.join().unwrap();
}

#[test]
fn eine_antwort_ohne_json_oder_result_ist_ein_fehler() {
    for (koerper, fehler) in [
        ("kein json", "Vektorindex-Antwort ist kein JSON"),
        ("{}", "Vektorindex-Antwort ohne result"),
    ] {
        let antwort = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{koerper}",
            koerper.len()
        );
        let (q, thread) = roh_server(antwort.into_bytes());
        assert_eq!(q.punkte("a", None).unwrap_err().0, fehler);
        thread.join().unwrap();
    }
}

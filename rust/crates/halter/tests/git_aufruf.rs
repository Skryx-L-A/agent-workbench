//! The op `git.aufruf` through the server of the holder (contract `rust/spec/git-adapter/README.md`, sections 2 and 5a):
//! the block `git` of `halter.json`, the secret `anmeldung.*` of the caller, the answer as `beginn`, `teil` and `ende`,
//! signed approvals redeemed once and the journal line without a value. The target is a stand-in on a loopback port;
//! only synthetic values.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, reason = "a test stops at the first failure")]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use halter::ablage::Ablage;
use halter::b64;
use halter::dienst::Dienst;
use halter::konfig;
use halter::pruefung::Rolle;
use serde_json::{Value, json};

const JETZT: i64 = 1_795_000_000_000;
const START: i64 = 1_794_996_400_000;
const WERT: &str = "synth-git-op-7d2e9a41c0b8f356";
const P1: &str = "wbgit_00000000000000000000000000000001";
const P2: &str = "wbgit_00000000000000000000000000000002";
const NEU: &str = "1111111111111111111111111111111111111111";
const NULL: &str = "0000000000000000000000000000000000000000";
const KID: &str = "DAMc/ficFkW9PBmFhH5Vbdo/8dvhOL3k3T8x/1x0Qoc=";
const SCHIEBEN: &str = "application/x-git-receive-pack-request";

/// Approvals signed by the synthetic decision point of [`KID`] (offline with `rust/spec/halter/werkzeug.py`): a push
/// approval `fg-gut-1` for `feature/ABC-12-neu` from nothing to [`NEU`] in the repository `4711`.
const GUT: &str = r#"{"daten":{"alt":"0000000000000000000000000000000000000000","art":"push","ausgestellt":1794999990000,"gueltig_bis":1795000030,"kennung":"fg-gut-1","kid":"stelle-git-1","neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-neu","repo_id":"4711"},"signatur":"jyCP7do7EB5boMtm6NMHhur0uWop+ORqzmOMTNssiLzi8phXSfPmvS5tUxLabLEYT6NsqaVwlOHL2jHKVbGKBw=="}"#;
/// The same change with the id `fg-gut-2`.
const GUT_ZWEI: &str = r#"{"daten":{"alt":"0000000000000000000000000000000000000000","art":"push","ausgestellt":1794999990000,"gueltig_bis":1795000030,"kennung":"fg-gut-2","kid":"stelle-git-1","neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-neu","repo_id":"4711"},"signatur":"ndnu99L3CzRD3rBSzdZKCsebwu2ipT/HrWCmil/7JPAoCtpMaLJT+TGnRnPpOFdk3/BsSOEDPx+2IqIrGs9pDw=="}"#;
/// An approval of the kind `jira` for the same change, `fg-jira-1`.
const JIRA: &str = r#"{"daten":{"alt":"0000000000000000000000000000000000000000","art":"jira","ausgestellt":1794999990000,"gueltig_bis":1795000030,"kennung":"fg-jira-1","kid":"stelle-git-1","neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-neu","repo_id":"4711"},"signatur":"t/yDrU4LMUG3PrSXHskLU8WWyE/MktyjOZeJ9dMlL4PM9nlQIl9Bxl6zcbaJWbFXgoRpzdA6y5IQfH8rixY9AQ=="}"#;
/// Signed by a key that is not in `kids`.
const FREMD: &str = r#"{"daten":{"alt":"0000000000000000000000000000000000000000","art":"push","ausgestellt":1794999990000,"gueltig_bis":1795000030,"kennung":"fg-fremd","kid":"stelle-git-1","neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-neu","repo_id":"4711"},"signatur":"OVB3hO31BQXmaswLl8+p4Z+tN24OCSEp3POjVdbvQaE4w8dF0ISDCc6cjFeEJWaMnA6IjMnuA+buwq7DK3lRAw=="}"#;
/// Valid, but for another ref.
const ANDERER_ZWEIG: &str = r#"{"daten":{"alt":"0000000000000000000000000000000000000000","art":"push","ausgestellt":1794999990000,"gueltig_bis":1795000030,"kennung":"fg-zweig","kid":"stelle-git-1","neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-alt","repo_id":"4711"},"signatur":"IYKbJL97bKq3uSrAAk5zgPi6eCcRCP1sIbHCHjv2M7dJPFp4alnbcKui5wS5OBdaJQ4mZ8mqw1O/kBxCvRa+Cg=="}"#;
/// Valid signature, `gueltig_bis` before the clock of the test.
const ABGELAUFEN: &str = r#"{"daten":{"alt":"0000000000000000000000000000000000000000","art":"push","ausgestellt":1794999000000,"gueltig_bis":1794999990,"kennung":"fg-frist","kid":"stelle-git-1","neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-neu","repo_id":"4711"},"signatur":"QrIbkXiDPWGje5H0nwwk+XJCQi8a/z74lqRmDDAewIZ9CqnSk0VL52zuSDdTbxI1I3xShDqD0lXEYHQsqxhpAw=="}"#;
/// Valid, but for another repository.
const ANDERES_REPO: &str = r#"{"daten":{"alt":"0000000000000000000000000000000000000000","art":"push","ausgestellt":1794999990000,"gueltig_bis":1795000030,"kennung":"fg-repo","kid":"stelle-git-1","neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-neu","repo_id":"4712"},"signatur":"J6NPp6RwPa4fgnmPQN9HnoQhJGHYSJU2cTuim1MqS4DuEFT5RbLjV07k6aEbf/IVjOCjS3WH6GCAfGWsxn/iDQ=="}"#;
/// Valid, but for another old id (another change of the same ref).
const ANDERES_ALT: &str = r#"{"daten":{"alt":"2222222222222222222222222222222222222222","art":"push","ausgestellt":1794999990000,"gueltig_bis":1795000030,"kennung":"fg-alt","kid":"stelle-git-1","neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-neu","repo_id":"4711"},"signatur":"eHnC24Diq7kmPFI/666Q5umuteLAicVdhjbRDHIk9fsDpNO+GpJalZrtgmgxg299pYUH0sbuUV0SXRoeYHFfBA=="}"#;

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
static JOURNAL: Mutex<Vec<u8>> = Mutex::new(Vec::new());

fn uhr() -> i64 {
    JETZT
}

fn journal(zeile: &[u8]) {
    JOURNAL.lock().expect("journal").extend_from_slice(zeile);
}

fn uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// A home with the levels of the store and the secret `anmeldung.git-eins` of this account.
fn heim() -> PathBuf {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let heim = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("git-aufruf-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&heim);
    std::fs::create_dir_all(&heim).expect("home");
    std::fs::set_permissions(&heim, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let mut g = heim.clone();
    for e in halter::ablage::EBENEN {
        g = g.join(e);
        std::fs::create_dir(&g).expect("level");
        std::fs::set_permissions(&g, std::fs::Permissions::from_mode(0o700)).expect("mode");
    }
    let p = g.join("anmeldung.git-eins");
    std::fs::write(&p, format!("{WERT}\n")).expect("secret");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).expect("mode");
    heim
}

/// The server of the holder with the role `rolle` for this process and the git target `eins` at `port`.
fn dienst(rolle: &str, port: u16) -> Arc<Dienst> {
    let k = json!({
        "fassung": 1,
        "konten": {uid().to_string(): {"person": null}},
        "rollen": {rolle: "wb-test"},
        "ziele": {},
        "server": {},
        "kids": {"stelle-git-1": KID},
        "git": {"ziele": {"eins": {"host": "127.0.0.1", "port": port, "tls": false, "benutzer": "oauth2",
            "schluessel": "anmeldung.git-eins", "platzhalter": P1, "projekte": {"gruppe/repo": "4711"},
            "geschuetzt": ["master", "develop"], "ticket_im_zweig": false}}},
    });
    let konfig = konfig::lesen(k.to_string().as_bytes()).expect("konfig");
    let heim = heim();
    let kette = heim.join("kette");
    std::fs::create_dir_all(&kette).expect("chain folder");
    let egid = rustix::process::getegid().as_raw();
    let mut d = Dienst::neu(
        konfig,
        Ablage::neu(&heim, uid()),
        uid(),
        START,
        BTreeMap::from([(egid, Rolle::aus_text(rolle).expect("role"))]),
        kette,
        uhr,
    );
    d.journal = journal;
    Arc::new(d)
}

/// A stand-in of the target: answers one request with `antwort` and gives back what it read.
fn attrappe(l: TcpListener, antwort: Vec<u8>) -> thread::JoinHandle<(Vec<u8>, TcpListener)> {
    thread::spawn(move || {
        let (mut s, _) = l.accept().expect("accept");
        s.set_read_timeout(Some(Duration::from_secs(30)))
            .expect("timeout");
        let mut b = Vec::new();
        let mut puf = [0u8; 4096];
        loop {
            let n = s.read(&mut puf).expect("read");
            assert!(n > 0, "head ends early");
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
        }
        s.write_all(&antwort).expect("answer");
        (b, l)
    })
}

fn nichts_angekommen(l: &TcpListener) {
    l.set_nonblocking(true).expect("nonblocking");
    assert_eq!(
        l.accept().map(|_| ()).map_err(|e| e.kind()),
        Err(std::io::ErrorKind::WouldBlock)
    );
}

/// Sends one request and reads the lines of the answer up to `ende` or `antwort`.
fn rufen(d: &Arc<Dienst>, anfrage: &Value) -> Vec<Value> {
    let (mut sitzung, halterseite) = UnixStream::pair().expect("pair");
    let d2 = Arc::clone(d);
    let faden = thread::spawn(move || d2.verbindung(halterseite));
    sitzung
        .set_read_timeout(Some(Duration::from_secs(60)))
        .expect("timeout");
    let mut zeile = halter::json::kanonisch(anfrage)
        .expect("canonical")
        .into_bytes();
    zeile.push(b'\n');
    sitzung.write_all(&zeile).expect("send");
    let mut leser = BufReader::new(sitzung.try_clone().expect("clone"));
    let mut aus = Vec::new();
    loop {
        let mut text = String::new();
        assert!(
            leser.read_line(&mut text).expect("line") > 0,
            "the holder ended early: {aus:?}"
        );
        let wert: Value = serde_json::from_str(&text).expect("json");
        let art = wert["art"].as_str().unwrap_or("").to_owned();
        aus.push(wert);
        if art == "ende" || art == "antwort" {
            break;
        }
    }
    let _ = sitzung.shutdown(std::net::Shutdown::Both);
    faden.join().expect("connection");
    aus
}

fn basic(p: &str) -> String {
    format!("Basic {}", b64::kodieren(format!("x:{p}").as_bytes()))
}

fn werbung(id: &str, platzhalter: Option<&str>) -> Value {
    json!({"abfrage": "service=git-upload-pack", "anmeldung": platzhalter.map(basic), "fassung": 1,
        "host": "127.0.0.1", "id": id, "koerper_b64": "", "kopf": {"user-agent": "git/2.55.0"}, "methode": "GET",
        "op": "git.aufruf", "pfad": "/gruppe/repo.git/info/refs"})
}

fn pkt(s: &str) -> String {
    format!("{:04x}{s}", s.len() + 4)
}

/// A push of `zweig` from nothing to [`NEU`] with the given signed approvals and push options (as git sends them with `-o`).
fn schub(id: &str, zweig: &str, freigaben: &[&str], optionen: &[&str]) -> Value {
    let caps = if optionen.is_empty() {
        "report-status"
    } else {
        "report-status push-options"
    };
    let mut koerper = pkt(&format!("{NULL} {NEU} refs/heads/{zweig}\0{caps}\n")).into_bytes();
    koerper.extend_from_slice(b"0000");
    if !optionen.is_empty() {
        for o in optionen {
            koerper.extend_from_slice(pkt(o).as_bytes());
        }
        koerper.extend_from_slice(b"0000");
    }
    koerper.extend_from_slice(b"PACK\0\0\0\x02");
    let mut v = json!({"abfrage": null, "anmeldung": basic(P1), "fassung": 1, "host": "127.0.0.1", "id": id,
        "koerper_b64": b64::kodieren(&koerper), "kopf": {"content-type": SCHIEBEN}, "methode": "POST",
        "op": "git.aufruf", "pfad": "/gruppe/repo.git/git-receive-pack"});
    if !freigaben.is_empty() {
        let liste: Vec<Value> = freigaben
            .iter()
            .map(|f| serde_json::from_str(f).expect("approval"))
            .collect();
        v["freigaben"] = Value::Array(liste);
    }
    v
}

fn teile(zeilen: &[Value]) -> Vec<u8> {
    zeilen
        .iter()
        .filter(|z| z["art"] == "teil")
        .flat_map(|z| b64::dekodieren(z["daten_b64"].as_str().expect("data")).expect("base64"))
        .collect()
}

fn code(zeilen: &[Value]) -> Option<String> {
    zeilen[0]["kopf"]["x-werkbank-code"]
        .as_str()
        .map(str::to_owned)
}

fn roh(zeilen: &[Value]) -> String {
    zeilen
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

/// No raw, Base64 or Basic form of the value in the answer lines.
fn ohne_wert(zeilen: &[Value]) {
    let t = roh(zeilen);
    let mut alle = teile(zeilen);
    alle.extend_from_slice(t.as_bytes());
    let alle = String::from_utf8_lossy(&alle).into_owned();
    for f in [
        WERT.to_owned(),
        b64::kodieren(WERT.as_bytes()),
        b64::kodieren(format!("oauth2:{WERT}").as_bytes()),
    ] {
        assert!(!alle.contains(&f), "value in the answer");
    }
}

fn journal_ohne_wert() -> String {
    let j = String::from_utf8_lossy(&JOURNAL.lock().expect("journal")).into_owned();
    assert!(!j.contains(WERT) && !j.contains(&b64::kodieren(format!("oauth2:{WERT}").as_bytes())));
    j
}

#[test]
fn werbung_traegt_den_wert_nur_zum_ziel() {
    let hoerer = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = hoerer.local_addr().expect("addr").port();
    let koerper = "001e# service=git-upload-pack\n00000000";
    let antwort = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/x-git-upload-pack-advertisement\r\ncontent-length: {}\r\n\r\n{koerper}",
        koerper.len()
    );
    let bediener = attrappe(hoerer, antwort.into_bytes());
    let d = dienst("bruecke", port);
    let z = rufen(&d, &werbung("w-1", Some(P1)));
    let (gesehen, hoerer) = bediener.join().expect("stand-in");
    assert_eq!(
        (z[0]["art"].as_str(), z[0]["status"].as_u64()),
        (Some("beginn"), Some(200)),
        "{}",
        roh(&z)
    );
    assert_eq!(teile(&z), koerper.as_bytes());
    assert_eq!(
        z.last().map(|e| (e["art"].clone(), e["ok"].clone())),
        Some((json!("ende"), json!(true)))
    );
    let gesehen = String::from_utf8_lossy(&gesehen).into_owned();
    let erwartet = format!(
        "authorization: Basic {}\r\n",
        b64::kodieren(format!("oauth2:{WERT}").as_bytes())
    );
    assert!(gesehen.contains(&erwartet), "token at the target");
    assert!(!gesehen.contains(P1), "placeholder at the target");
    ohne_wert(&z);
    let j = journal_ohne_wert();
    assert!(
        j.contains("git git.gesendet 200 eins GET /gruppe/repo.git/info/refs"),
        "{j}"
    );
    nichts_angekommen(&hoerer);
}

#[test]
fn ohne_platzhalter_oder_mit_fremdem_erreicht_nichts_das_ziel() {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let d = dienst("bruecke", port);
    let z = rufen(&d, &werbung("w-2", None));
    assert_eq!(
        (z[0]["status"].as_u64(), code(&z).as_deref()),
        (Some(401), Some("git.anmeldung")),
        "{}",
        roh(&z)
    );
    let z = rufen(&d, &werbung("w-3", Some(P2)));
    assert_eq!(
        (z[0]["status"].as_u64(), code(&z).as_deref()),
        (Some(403), Some("git.platzhalter_unbekannt"))
    );
    let mut fremd = werbung("w-4", Some(P1));
    fremd["host"] = json!("git.example.invalid");
    let z = rufen(&d, &fremd);
    assert_eq!(
        (z[0]["status"].as_u64(), code(&z).as_deref()),
        (Some(403), Some("git.ziel_unbekannt"))
    );
    nichts_angekommen(&l);
}

#[test]
fn nur_die_bruecke_darf_rufen() {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    for rolle in ["hub", "oberflaeche"] {
        let d = dienst(rolle, port);
        let z = rufen(&d, &werbung("w-5", Some(P1)));
        assert_eq!(
            (z[0]["art"].as_str(), z[0]["code"].as_str()),
            (Some("antwort"), Some("halter.rolle")),
            "{}",
            roh(&z)
        );
    }
    nichts_angekommen(&l);
}

#[test]
fn schub_nur_mit_gueltiger_freigabe_und_nur_einmal() {
    const W: &str = "wb-freigabe=";
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let d = dienst("bruecke", port);
    let fall = |id: &str, liste: &[&str], optionen: &[&str]| {
        let z = rufen(&d, &schub(id, "feature/ABC-12-neu", liste, optionen));
        assert_eq!(
            (z[0]["status"].as_u64(), code(&z).as_deref()),
            (Some(403), Some("git.push_ohne_freigabe")),
            "{id}: {}",
            roh(&z)
        );
    };
    fall("s-1", &[], &[]);
    fall("s-2", &[GUT], &[]);
    fall("s-3", &[], &["wb-freigabe=fg-gut-1"]);
    fall("s-4", &[FREMD], &[&format!("{W}fg-fremd")]);
    fall("s-5", &[ANDERER_ZWEIG], &[&format!("{W}fg-zweig")]);
    fall("s-6", &[ABGELAUFEN], &[&format!("{W}fg-frist")]);
    fall("s-7", &[ANDERES_REPO], &[&format!("{W}fg-repo")]);
    fall("s-8", &[ANDERES_ALT], &[&format!("{W}fg-alt")]);
    // the kind counts: a push approval named as a Jira approval, a Jira approval without a push approval
    fall("s-9", &[GUT], &["wb-jira-freigabe=fg-gut-1"]);
    fall("s-10", &[JIRA], &["wb-freigabe=fg-jira-1"]);
    // a named Jira approval that is missing, an id of another form, an id named twice
    fall(
        "s-11",
        &[GUT],
        &["wb-freigabe=fg-gut-1", "wb-jira-freigabe=fg-jira-1"],
    );
    fall(
        "s-12",
        &[GUT],
        &["wb-freigabe=fg-gut-1", "wb-freigabe=../fg-gut-1"],
    );
    fall(
        "s-13",
        &[GUT],
        &["wb-freigabe=fg-gut-1", "wb-jira-freigabe=fg-gut-1"],
    );
    nichts_angekommen(&l);
    l.set_nonblocking(false).expect("blocking");
    let antwort = b"HTTP/1.1 200 OK\r\ncontent-type: application/x-git-receive-pack-result\r\ncontent-length: 8\r\n\r\n0000done".to_vec();
    let h = attrappe(l, antwort.clone());
    let z = rufen(
        &d,
        &schub(
            "s-14",
            "feature/ABC-12-neu",
            &[GUT],
            &["wb-freigabe=fg-gut-1"],
        ),
    );
    let (gesehen, l) = h.join().expect("stand-in");
    assert_eq!(z[0]["status"].as_u64(), Some(200), "{}", roh(&z));
    assert_eq!(teile(&z), b"0000done");
    let gesehen = String::from_utf8_lossy(&gesehen).into_owned();
    assert!(gesehen.contains("refs/heads/feature/ABC-12-neu"));
    assert!(
        gesehen.contains("wb-freigabe=fg-gut-1"),
        "the option goes on to the gate"
    );
    ohne_wert(&z);
    // the same approval a second time
    fall("s-15", &[GUT], &["wb-freigabe=fg-gut-1"]);
    // a push with its Jira approval: both ids are used
    l.set_nonblocking(false).expect("blocking");
    let h = attrappe(l, antwort);
    let beide = ["wb-freigabe=fg-gut-2", "wb-jira-freigabe=fg-jira-1"];
    let z = rufen(
        &d,
        &schub("s-16", "feature/ABC-12-neu", &[GUT_ZWEI, JIRA], &beide),
    );
    let (_, l) = h.join().expect("stand-in");
    assert_eq!(z[0]["status"].as_u64(), Some(200), "{}", roh(&z));
    fall("s-17", &[GUT_ZWEI, JIRA], &beide);
    let z = rufen(
        &d,
        &schub("s-18", "develop", &[GUT], &["wb-freigabe=fg-gut-1"]),
    );
    assert_eq!(code(&z).as_deref(), Some("git.zweig_gesperrt"));
    journal_ohne_wert();
    nichts_angekommen(&l);
}

#[test]
fn form_der_op() {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    let d = dienst("bruecke", port);
    let mut ohne = werbung("f-1", Some(P1));
    ohne.as_object_mut().expect("object").remove("anmeldung");
    let mut kopf = werbung("f-2", Some(P1));
    kopf["kopf"]["authorization"] = json!(basic(P1));
    let mut leer = schub("f-3", "feature/ABC-12-neu", &[], &[]);
    leer["freigaben"] = json!([]);
    for a in [ohne, kopf, leer] {
        let z = rufen(&d, &a);
        assert_eq!(
            (z.len(), z[0]["art"].as_str(), z[0]["ok"].as_bool()),
            (1, Some("antwort"), Some(false)),
            "{}",
            roh(&z)
        );
    }
    nichts_angekommen(&l);
}

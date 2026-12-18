//! The server over a real pipe of `peerkanal` and the disk of the service account through `winsys`, for the Windows VM (plan
//! "Halter unter Windows", block H-W3/H-W4). The test runs as the person of the VM: its own SID is the one account of `konten`
//! (role `oberflaeche`), the pipe has its own name, and the folders lie below the temporary folder of the person. What the
//! service account adds (the SID `NT SERVICE\wb-halter`, the folders under `%ProgramData%`, the bridge as a service) stays for
//! the outside tests W1, W12 and W13 of the contract.
#![cfg(windows)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use halter::ablage_windows::{Dateien, Windows};
use halter::b64;
use halter::dienst::Dienst;
use halter::konfig::{self, Plattform};
use halter::pipe::{self, Haltesignal, Panikende, Pipe, Prozessende, SidRollen};
use halter::speicher::Speicher;
use halter::start_windows::{self, Echt, Orte};
use serde_json::{Value, json};

fn uhr() -> i64 {
    halter::dienst::jetzt_ms()
}

/// A folder `halter` below the temporary folder, with `geheim` and `protokoll` made as the start makes them.
fn orte(name: &str) -> Orte {
    let basis = std::env::temp_dir().join(format!("halter-vm-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&basis);
    std::fs::create_dir_all(&basis).expect("folder");
    let orte = Orte {
        eltern: basis.clone(),
        halter: basis.join("halter"),
    };
    std::fs::create_dir(&orte.halter).expect("folder halter");
    Echt.ordner_anlegen(&orte.geheim())
        .expect("own folder geheim");
    Echt.ordner_anlegen(&orte.protokoll())
        .expect("own folder protokoll");
    orte
}

fn eigene_sid() -> String {
    peerkanal::eigene_sid()
        .expect("own SID")
        .als_str()
        .to_owned()
}

struct Lauf {
    name: peerkanal::Kanalname,
    eigen: String,
    halt: Arc<AtomicBool>,
    speicher_orte: Orte,
}

/// The server over the pipe `name` with the own SID as person.
fn starten(name: &str, orte: Orte) -> Lauf {
    let eigen = eigene_sid();
    let k = json!({"fassung": 1, "konten": {eigen.clone(): {"person": null}}, "rollen": {}, "ziele": {}, "server": {},
        "kids": {}});
    let konfig = konfig::lesen_als(k.to_string().as_bytes(), Plattform::Windows).expect("konfig");
    let konten: BTreeSet<String> = konfig.konten.keys().cloned().collect();
    let speicher = Windows::neu(Echt, orte.geheim(), orte.modellwahl(), konten.clone());
    let d = Arc::new(Dienst::mit_speicher(
        konfig,
        Box::new(speicher),
        uhr(),
        orte.protokoll(),
        uhr,
    ));
    let kanal = peerkanal::Kanalname::neu(name).expect("name");
    let v = peerkanal::ServerVorgabe::neu(
        kanal.clone(),
        vec![peerkanal::Erlaubnis::Windows {
            sid: peerkanal::Sid::neu(&eigen).expect("SID"),
            appcontainer_sid: None,
        }],
        20,
    );
    let server = Arc::new(Pipe(peerkanal::Server::anlegen(v).expect("pipe")));
    let rollen = Arc::new(SidRollen::neu(konten, BTreeMap::new()));
    let halt = Arc::new(AtomicBool::new(false));
    let signal: Arc<dyn Haltesignal> = halt.clone();
    // a panic of a thread ends the test program with 70, as the service
    let panikende: Arc<dyn Panikende> = Arc::new(Prozessende);
    std::thread::spawn(move || pipe::annehmen_pipe(&d, &server, &rollen, &signal, &panikende, 20));
    Lauf {
        name: kanal,
        eigen,
        halt,
        speicher_orte: orte,
    }
}

struct Client(peerkanal::Verbindung);

impl Client {
    fn neu(l: &Lauf) -> Client {
        let v = peerkanal::ClientVorgabe {
            name: l.name.clone(),
            erwartet: peerkanal::Erwartet::Windows {
                sid: peerkanal::Sid::neu(&l.eigen).expect("SID"),
            },
            frist: Duration::from_secs(10),
            unix_ordner: None,
        };
        let mut c = peerkanal::verbinden(&v).expect("connect");
        c.lesefrist(Some(Duration::from_secs(20)));
        Client(c)
    }

    fn senden(&mut self, v: &Value) {
        let mut z = halter::json::kanonisch(v).expect("canonical").into_bytes();
        z.push(b'\n');
        let _ = self.0.write_all(&z);
    }

    fn eine(&mut self) -> Option<Value> {
        let mut z = Vec::new();
        let mut b = [0u8; 1];
        loop {
            match self.0.read(&mut b) {
                Ok(1) if b[0] == b'\n' => return serde_json::from_slice(&z).ok(),
                Ok(1) => z.push(b[0]),
                _ => return None,
            }
        }
    }
}

fn pfad(o: &Orte, teile: &[&str]) -> PathBuf {
    teile.iter().fold(o.halter.clone(), |p, t| p.join(t))
}

/// VM: the person hands its login over through the pipe; the file lies in `geheim\<SID>` with the own list of the account that
/// runs the server, the chain line came first, and the start (step 3) takes the files of the chain at the next start (OPEN 39).
#[test]
fn uebergabe_ueber_die_pipe_und_naechster_start() {
    let l = starten(
        &format!("wb-halter-test-{}-a", std::process::id()),
        orte("a"),
    );
    let mut c = Client::neu(&l);
    c.senden(&json!({"fassung": 1, "id": "g-1", "name": "anmeldung.copilot", "op": "anmeldung.uebergeben",
        "wert_b64": b64::kodieren(b"token-der-vm")}));
    let antwort = c.eine().expect("answer");
    assert_eq!(
        antwort["ok"],
        json!(true),
        "answer to the handover: {antwort}"
    );
    c.senden(
        &json!({"fassung": 1, "id": 2, "name": "anmeldung.copilot", "op": "schluessel.vorhanden"}),
    );
    let antwort = c.eine().expect("answer");
    assert_eq!(
        antwort["vorhanden"],
        json!(true),
        "answer to the look: {antwort}"
    );
    let o = &l.speicher_orte;
    let datei = pfad(o, &["geheim", &l.eigen, "anmeldung.copilot"]);
    assert_eq!(
        Echt.eigen_lesen(&datei, 100).expect("own file"),
        b"token-der-vm\n"
    );
    assert_eq!(start_windows::ablage_pruefen(&Echt, o), Ok(()));
    assert_eq!(start_windows::kette_pruefen(&Echt, o), Ok(()));
    let s = Windows::neu(
        Echt,
        o.geheim(),
        o.modellwahl(),
        BTreeSet::from([l.eigen.clone()]),
    );
    assert_eq!(s.alle().len(), 1);
    l.halt.store(true, Ordering::SeqCst);
}

/// VM, W12 for one person: of 17 open connections exactly one gets `halter.zu_viele`.
#[test]
fn siebzehn_verbindungen_einer_person() {
    let l = starten(
        &format!("wb-halter-test-{}-b", std::process::id()),
        orte("b"),
    );
    let mut alle: Vec<Client> = (0..17).map(|_| Client::neu(&l)).collect();
    for (i, c) in alle.iter_mut().enumerate() {
        c.senden(&json!({"fassung": 1, "id": i, "name": "anmeldung.copilot", "op": "schluessel.vorhanden"}));
    }
    let zu_viele = alle
        .iter_mut()
        .map(|c| c.eine().is_some_and(|z| z["code"] == "halter.zu_viele"))
        .filter(|ja| *ja)
        .count();
    assert_eq!(zu_viele, 1);
    l.halt.store(true, Ordering::SeqCst);
}

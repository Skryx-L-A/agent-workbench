#![allow(
    clippy::many_single_char_names,
    reason = "test helpers favour short, explicit code"
)]
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicU8, Ordering};

use formate::kette::pruefe_quelle;
use peerkanal::{ClientVorgabe, Erwartet, verbinden};

use super::*;
use crate::modellklassen::Unlesbar;

const LADEN: i64 = 1_795_179_540_000;

fn einstellungen() -> String {
    json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern", "netzziele": []}],
        "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
        "mcp": {"tickets": {"inventar_freigegeben": true, "lesen": ["get"], "schreiben": ["update"], "freigabe": true, "frist_ms": 60000, "einloesefrist_ms": 30000}}
    })
    .to_string()
}

/// A folder of the test with everything a point needs; removed at the end.
struct Aufbau(PathBuf);

impl Aufbau {
    fn neu(name: &str) -> Self {
        let basis = testordner::basis().canonicalize().expect("tmp");
        let p = basis.join(format!("sh{}{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        for d in ["", "k", "pb", "pr"] {
            fs::create_dir_all(p.join(d)).expect("dir");
            fs::set_permissions(p.join(d), fs::Permissions::from_mode(0o700)).expect("chmod");
        }
        let datei = |n: &str, b: &[u8]| {
            fs::write(p.join(n), b).expect("file");
            fs::set_permissions(p.join(n), fs::Permissions::from_mode(0o600)).expect("chmod");
        };
        datei("einstellungen.json", einstellungen().as_bytes());
        datei("h1.key", &[1u8; 32]);
        Self(p)
    }

    fn konfig(&self) -> Konfig {
        let ich = rustix::process::geteuid().as_raw();
        let e = || {
            vec![Erlaubnis::Unix {
                uid: ich,
                gid: None,
            }]
        };
        Konfig {
            ordner: self.0.join("k"),
            erlaubt: [e(), e(), e()],
            brain_mensch: None,
            brain_mensch_ort: None,
            konsole: None,
            konsole_ort: None,
            schluessel_h1_bm: None,
            schluessel_schein: None,
            einstellungen: self.0.join("einstellungen.json"),
            schluessel_h1: self.0.join("h1.key"),
            protokoll: self.0.join("pr"),
            personenbezug: self.0.join("pb"),
            vorgabe: self.0.join("fehlt.json"),
            firmenvorgabe: None,
        }
    }
}

impl Drop for Aufbau {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn zaehlend() -> personen::Zufall {
    let n = Arc::new(AtomicU8::new(1));
    Box::new(move || Some([n.fetch_add(1, Ordering::SeqCst); 32]))
}

fn rahmen(vorgang: &str, eingabe: &Value) -> Vorgang {
    rahmen_lesen(
        json!({"vorgang": vorgang, "eingabe": eingabe})
            .to_string()
            .as_bytes(),
    )
    .expect("frame")
}

fn start() -> Value {
    let s = json!({"fassung": 1, "sitzung": "s-1", "harness": "claude", "modell": "m", "route": "cloud-beispiel",
                   "kunde": null, "arbeitsordner": "/srv/beispiel/projekt"});
    json!({"start": {"text": s.to_string()}})
}

fn antwort(z: &[u8]) -> Value {
    serde_json::from_slice(z).expect("answer")
}

#[test]
fn die_konfiguration_ist_geschlossen() {
    let gut = json!({"fassung": 1, "ordner": "/srv/beispiel/k", "einstellungen": "/srv/beispiel/e.json",
        "schluessel_h1": "/srv/beispiel/h1.key", "protokoll": "/srv/beispiel/pr", "personenbezug": "/srv/beispiel/pb",
        "vorgabe": "/etc/beispiel/vorgabe.json",
        "erlaubt": {"kern": [{"uid": 501}], "hub": [{"uid": 502}], "mensch": [{"uid": 501}, {"uid": 503}]}});
    let k = konfig_lesen(gut.to_string().as_bytes()).expect("config");
    assert_eq!(
        k.erlaubt[2],
        vec![
            Erlaubnis::Unix {
                uid: 501,
                gid: None
            },
            Erlaubnis::Unix {
                uid: 503,
                gid: None
            }
        ]
    );
    let mit = |f: &dyn Fn(&mut Value)| {
        let mut v = gut.clone();
        f(&mut v);
        konfig_lesen(v.to_string().as_bytes()).err()
    };
    let falsch: [&dyn Fn(&mut Value); 8] = [
        &|v| v["fassung"] = json!(2),
        &|v| v["x"] = json!(1),
        &|v| v["ordner"] = json!("relativ/k"),
        &|v| v["erlaubt"]["hub"] = json!([]),
        &|v| v["erlaubt"]["agent"] = json!([{"uid": 1}]),
        &|v| v["erlaubt"]["kern"] = json!([{"uid": 1, "gid": 2}]),
        &|v| v["erlaubt"]["kern"] = json!([{"sid": "S-1-5-18"}]),
        &|v| {
            v.as_object_mut().expect("object").remove("vorgabe");
        },
    ];
    for f in falsch {
        assert_eq!(mit(f), Some("konfig_ungueltig"));
    }
}

#[test]
fn der_rahmen_ist_streng() {
    assert!(rahmen_lesen(br#"{"vorgang":"mcp.offene","eingabe":{}}"#).is_some());
    for falsch in [
        &br#"{"vorgang":"mcp.offene"}"#[..],
        br#"{"vorgang":"mcp.offene","eingabe":{},"aufrufer":"mensch"}"#,
        br#"{"vorgang":"mcp.unbekannt","eingabe":{}}"#,
        br#"{"vorgang":7,"eingabe":{}}"#,
        br#"{"vorgang":"mcp.offene","eingabe":{},"eingabe":{}}"#,
        br#"{"vorgang":"mcp.offene","eingabe":{}} x"#,
        b"[]",
    ] {
        assert!(
            rahmen_lesen(falsch).is_none(),
            "{}",
            String::from_utf8_lossy(falsch)
        );
    }
    let gross = format!(
        r#"{{"vorgang":"mcp.offene","eingabe":{{"x":"{}"}}}}"#,
        "a".repeat(RAHMEN_MAX)
    );
    assert!(rahmen_lesen(gross.as_bytes()).is_none());
    assert_eq!(antwort(&rahmenfehler())["code"], "stelle.eingabe_ungueltig");
}

#[test]
fn erst_die_zeilen_dann_zustand_und_antwort() {
    let a = Aufbau::neu("zeilen");
    let k = a.konfig();
    let mut s = laden_aus(&k, false, zaehlend(), None).expect("load");
    let r = antwort(&s.ereignis(
        Aufrufer::Kern,
        rahmen("sitzung.starten", &start()),
        LADEN + 1,
    ));
    assert_eq!(r["ergebnis"], "gestartet");
    // the month file of the event by its name: the folder also holds the anchor file. The time of the lines is the
    // effective time of the state (never before the load time, which is the clock now), not the time of the event,
    // so the month comes from the state and the test holds in every month.
    let datei = k
        .protokoll
        .join(formate::kette::abschnitt("stelle", s.zustand.zeit_max()).expect("name"));
    let erste = fs::read_to_string(&datei).expect("read");
    assert!(erste.contains("sitzung.gestartet"));
    // a second writer changes the chain: every event with lines fails closed, the state stays
    fs::write(&datei, format!("{erste}x\n")).expect("write");
    let r = antwort(&s.ereignis(
        Aufrufer::Kern,
        rahmen("sitzung.starten", &start()),
        LADEN + 2,
    ));
    assert_eq!(r["code"], "stelle.protokoll_fehler");
    // an event without lines still answers
    let r = antwort(&s.ereignis(
        Aufrufer::Mensch,
        rahmen("mcp.offene", &json!({})),
        LADEN + 3,
    ));
    assert_eq!(r["ergebnis"], "offene");
    // a new point refuses to start on a broken chain
    assert_eq!(
        laden_aus(&k, false, zaehlend(), None).err(),
        Some("protokoll_gebrochen")
    );
}

#[test]
fn das_pseudonym_kommt_aus_dem_speicher_der_huelle() {
    let a = Aufbau::neu("ps");
    let mut s = laden_aus(&a.konfig(), false, zaehlend(), None).expect("load");
    let eins = antwort(&s.ereignis(
        Aufrufer::Kern,
        rahmen("person.pseudonym", &json!({"kennung": "uid-501"})),
        LADEN,
    ));
    let zwei = antwort(&s.ereignis(
        Aufrufer::Kern,
        rahmen("person.pseudonym", &json!({"kennung": "uid-501"})),
        LADEN,
    ));
    assert_eq!(eins["ergebnis"], "pseudonym");
    assert_eq!(eins, zwei);
    let z = fs::read_to_string(a.0.join("pb/zuordnung.json")).expect("store");
    assert!(z.contains("uid-501"));
    for d in fs::read_dir(a.0.join("pr")).expect("dir").flatten() {
        assert!(
            !fs::read_to_string(d.path())
                .expect("read")
                .contains("uid-501"),
            "no identifier in the chain"
        );
    }
}

#[test]
fn ohne_sichere_teile_startet_die_stelle_nicht() {
    let a = Aufbau::neu("unsicher");
    let k = a.konfig();
    fs::set_permissions(&k.schluessel_h1, fs::Permissions::from_mode(0o644)).expect("chmod");
    assert_eq!(
        laden_aus(&k, false, zaehlend(), None).err(),
        Some("datei_unsicher")
    );
    fs::set_permissions(&k.schluessel_h1, fs::Permissions::from_mode(0o600)).expect("chmod");
    fs::write(&k.schluessel_h1, [1u8; 31]).expect("short key");
    assert_eq!(
        laden_aus(&k, false, zaehlend(), None).err(),
        Some("schluessel_ungueltig")
    );
    fs::write(&k.schluessel_h1, [1u8; 32]).expect("key");
    fs::set_permissions(&k.personenbezug, fs::Permissions::from_mode(0o755)).expect("chmod");
    assert_eq!(
        laden_aus(&k, false, zaehlend(), None).err(),
        Some(personen::fehler::UNSICHER)
    );
    fs::set_permissions(&k.personenbezug, fs::Permissions::from_mode(0o700)).expect("chmod");
    assert!(laden_aus(&k, false, zaehlend(), None).is_ok());
}

#[test]
fn ohne_vorgabe_gibt_es_keinen_worker_mit_vorgabe_nach_den_regeln() {
    let a = Aufbau::neu("worker");
    let mut k = a.konfig();
    let anfordern = |s: &mut Stelle| {
        // section 15.3: route and kunde are those of the orchestrator
        let e = json!({"sitzung": "s-1", "rolle": "pruefer", "harness": "claude", "modell": "m-1", "effort": "mittel", "laufend": 0,
                       "route": "cloud-beispiel", "kunde": null});
        antwort(&s.ereignis(Aufrufer::Kern, rahmen("worker.anfordern", &e), LADEN + 5))
    };
    let mut s = laden_aus(&k, false, zaehlend(), None).expect("load");
    s.ereignis(
        Aufrufer::Kern,
        rahmen("sitzung.starten", &start()),
        LADEN + 1,
    );
    assert_eq!(anfordern(&mut s)["code"], "stelle.vorgabe_fehlt");
    // the default of a user that is not root counts only in a test build that names this owner
    let v = a.0.join("vorgabe.json");
    fs::write(&v, br#"{"fassung":1,"worker":{"hoechstzahl":1,"harness":["claude"],"modelle":["m-1"],"effort":["mittel"]}}"#)
        .expect("default");
    fs::set_permissions(&v, fs::Permissions::from_mode(0o644)).expect("chmod");
    k.vorgabe = v;
    drop(s);
    let mut s = laden_aus(&k, false, zaehlend(), None).expect("load");
    s.ereignis(
        Aufrufer::Kern,
        rahmen("sitzung.starten", &start()),
        LADEN + 1,
    );
    assert_eq!(
        anfordern(&mut s)["code"],
        "stelle.vorgabe_fehlt",
        "owner not root"
    );
    let ich = rustix::process::geteuid().as_raw();
    if vorgabe::lesen(&k.vorgabe, Some(ich)).is_none() {
        return; // a folder above the temp folder is open for others: the rest cannot be shown here
    }
    let mut s = laden_aus(&k, false, zaehlend(), Some(ich)).expect("load");
    s.ereignis(
        Aufrufer::Kern,
        rahmen("sitzung.starten", &start()),
        LADEN + 1,
    );
    assert_eq!(anfordern(&mut s)["ergebnis"], "frei");
}

#[test]
fn die_kanaele_pruefen_die_gegenseite_und_bedienen_frames() {
    let a = Aufbau::neu("kanal");
    let k = a.konfig();
    let stelle = laden_aus(&k, false, zaehlend(), None).expect("load");
    let server = kanaele_anlegen(&k).expect("channels");
    // a second point on the same folder finds the names taken
    assert_eq!(kanaele_anlegen(&k).err(), Some("pk.name_belegt"));
    let (tx, rx) = mpsc::channel();
    for (art, s) in server {
        let s = Arc::new(s);
        let tx = tx.clone();
        std::thread::spawn(move || annehmen_schleife(&s, art, &tx));
    }
    drop(tx);
    std::thread::spawn(move || schleife(stelle, &rx));
    let ich = rustix::process::geteuid().as_raw();
    let client = |name: &str, uid: u32| ClientVorgabe {
        name: Kennung::neu(name).expect("name"),
        erwartet: Erwartet::Unix { uid },
        frist: Duration::from_secs(2),
        unix_ordner: Some(k.ordner.clone()),
    };
    let frage = |name: &str, zeile: &str| -> Value {
        let mut v = verbinden(&client(name, ich)).expect("connect");
        // a missing, short or unended answer line fails here at once, not at the time limit of the whole run
        v.lesefrist(Some(Duration::from_secs(5)));
        v.write_all(zeile.as_bytes()).expect("write");
        let mut leser = BufReader::new(v);
        let mut a = Vec::new();
        leser.read_until(b'\n', &mut a).expect("read");
        assert_eq!(a.pop(), Some(b'\n'), "the answer is one line");
        antwort(&a)
    };
    let s = json!({"vorgang": "sitzung.starten", "eingabe": start()}).to_string() + "\n";
    assert_eq!(frage("stelle-kern", &s)["ergebnis"], "gestartet");
    // the kind is the kind of the channel: the same frame on the channel of the human is refused
    assert_eq!(
        frage("stelle-mensch", &s)["code"],
        "stelle.aufrufer_nicht_erlaubt"
    );
    assert_eq!(
        frage(
            "stelle-mensch",
            "{\"vorgang\":\"mcp.offene\",\"eingabe\":{}}\n"
        )["ergebnis"],
        "offene"
    );
    // a frame error answers once and closes
    assert_eq!(
        frage("stelle-hub", "kein json\n")["code"],
        "stelle.eingabe_ungueltig"
    );
    // a client that expects another owner never reaches the point
    let fremd = verbinden(&client("stelle-kern", ich + 1))
        .err()
        .map(|f| f.code);
    assert_eq!(fremd, Some(peerkanal::Code::FalscherServer));
}

#[test]
fn brain_mensch_ist_ein_wahlweiser_schluessel_mit_eigener_uid() {
    let gut = json!({"fassung": 1, "ordner": "/srv/beispiel/k", "einstellungen": "/srv/beispiel/e.json",
        "schluessel_h1": "/srv/beispiel/h1.key", "protokoll": "/srv/beispiel/pr", "personenbezug": "/srv/beispiel/pb",
        "vorgabe": "/etc/beispiel/vorgabe.json",
        "erlaubt": {"kern": [{"uid": 501}], "hub": [{"uid": 502}], "mensch": [{"uid": 501}, {"uid": 503}]}});
    let k = konfig_lesen(gut.to_string().as_bytes()).expect("config");
    assert_eq!(k.brain_mensch, None, "without the key no channel");
    let mit = |b: Value| {
        let mut v = gut.clone();
        v["erlaubt"]["brain_mensch"] = b;
        konfig_lesen(v.to_string().as_bytes())
    };
    let k = mit(json!([{"uid": 504}])).expect("config");
    assert_eq!(
        k.brain_mensch,
        Some(vec![Erlaubnis::Unix {
            uid: 504,
            gid: None
        }])
    );
    // the uid of kern, hub or mensch: one account would reach both ways and pass by the separation through `bm-`
    for uid in [501, 502, 503] {
        assert_eq!(
            mit(json!([{"uid": uid}])).err(),
            Some("konfig_ungueltig"),
            "{uid}"
        );
        assert_eq!(
            mit(json!([{"uid": 504}, {"uid": uid}])).err(),
            Some("konfig_ungueltig"),
            "{uid} as the second entry"
        );
    }
    for falsch in [
        json!([]),
        json!([{"uid": 504, "gid": 1}]),
        json!({"uid": 504}),
    ] {
        assert_eq!(
            mit(falsch.clone()).err(),
            Some("konfig_ungueltig"),
            "{falsch}"
        );
    }
    // a fourth key of another name opens no channel, and five keys are no configuration
    let mut v = gut.clone();
    v["erlaubt"]["brain"] = json!([{"uid": 504}]);
    assert_eq!(
        konfig_lesen(v.to_string().as_bytes()).err(),
        Some("konfig_ungueltig")
    );
    v["erlaubt"]["brain_mensch"] = json!([{"uid": 505}]);
    assert_eq!(
        konfig_lesen(v.to_string().as_bytes()).err(),
        Some("konfig_ungueltig")
    );
}

#[test]
fn der_kanal_von_brain_mensch_gibt_es_nur_mit_seinem_schluessel() {
    let a = Aufbau::neu("bmohne");
    let arten: Vec<Aufrufer> = kanaele_anlegen(&a.konfig())
        .expect("channels")
        .into_iter()
        .map(|(art, _)| art)
        .collect();
    assert_eq!(arten, [Aufrufer::Kern, Aufrufer::Hub, Aufrufer::Mensch]);
    // with the key: the own account is brain_mensch only, the three other kinds belong to another account
    let b = Aufbau::neu("bmmit");
    let ich = rustix::process::geteuid().as_raw();
    let mut k = b.konfig();
    let fremd = || {
        vec![Erlaubnis::Unix {
            uid: ich + 1,
            gid: None,
        }]
    };
    k.erlaubt = [fremd(), fremd(), fremd()];
    k.brain_mensch = Some(vec![Erlaubnis::Unix {
        uid: ich,
        gid: None,
    }]);
    let stelle = laden_aus(&k, false, zaehlend(), None).expect("load");
    let server = kanaele_anlegen(&k).expect("channels");
    let arten: Vec<Aufrufer> = server.iter().map(|(art, _)| *art).collect();
    assert_eq!(
        arten,
        [
            Aufrufer::Kern,
            Aufrufer::Hub,
            Aufrufer::Mensch,
            Aufrufer::BrainMensch
        ]
    );
    let (tx, rx) = mpsc::channel();
    for (art, s) in server {
        let s = Arc::new(s);
        let tx = tx.clone();
        std::thread::spawn(move || annehmen_schleife(&s, art, &tx));
    }
    drop(tx);
    std::thread::spawn(move || schleife(stelle, &rx));
    let frage = |zeile: &str| -> Value {
        let c = ClientVorgabe {
            name: Kennung::neu(KANAL_BRAIN_MENSCH.1).expect("name"),
            erwartet: Erwartet::Unix { uid: ich },
            frist: Duration::from_secs(2),
            unix_ordner: Some(k.ordner.clone()),
        };
        let mut v = verbinden(&c).expect("connect");
        v.lesefrist(Some(Duration::from_secs(5)));
        v.write_all(zeile.as_bytes()).expect("write");
        let mut leser = BufReader::new(v);
        let mut a = Vec::new();
        leser.read_until(b'\n', &mut a).expect("read");
        assert_eq!(a.pop(), Some(b'\n'), "the answer is one line");
        antwort(&a)
    };
    let ps = json!({"vorgang": "person.pseudonym", "eingabe": {"kennung": "x"}}).to_string() + "\n";
    assert_eq!(frage(&ps)["ergebnis"], "pseudonym");
    // the kind is the kind of the channel: the store holds `bm-x`, and a start on this channel is refused
    let z = fs::read_to_string(b.0.join("pb/zuordnung.json")).expect("store");
    assert!(z.contains("\"bm-x\""), "{z}");
    let s = json!({"vorgang": "sitzung.starten", "eingabe": start()}).to_string() + "\n";
    assert_eq!(frage(&s)["code"], "stelle.aufrufer_nicht_erlaubt");
}

/// A FIFO of the own user with the mode 0600 and a writer that sends `bytes` once a reader opens it: no regular file, but
/// readable to the end, so only the check of the type refuses it.
fn fifo_mit(p: &Path, bytes: &'static [u8]) -> std::thread::JoinHandle<()> {
    let status = std::process::Command::new("mkfifo")
        .args(["-m", "600"])
        .arg(p)
        .status()
        .expect("mkfifo");
    assert!(status.success(), "mkfifo");
    let ziel = p.to_path_buf();
    std::thread::spawn(move || {
        use std::io::Write;
        if let Ok(mut f) = fs::OpenOptions::new().write(true).open(&ziel) {
            let _ = f.write_all(bytes);
        }
    })
}

#[test]
fn der_schluessel_des_dienstes_ist_genau_0600_und_32_byte() {
    let a = Aufbau::neu("schluessel");
    let p = a.0.join("sk");
    let schreiben = |bytes: &[u8], modus: u32| {
        let _ = fs::remove_file(&p);
        fs::write(&p, bytes).expect("write");
        fs::set_permissions(&p, fs::Permissions::from_mode(modus)).expect("chmod");
    };
    schreiben(&[3; 32], 0o600);
    assert_eq!(schluessel_lesen(&p), Ok([3; 32]));
    assert_eq!(crate::schluessel_h1(&p), Some([3; 32]));
    for (bytes, modus) in [
        (&[3u8; 32][..], 0o644),
        (&[3; 32][..], 0o400),
        (&[3; 32][..], 0o4600),
        (&[3; 31][..], 0o600),
        (&[3; 33][..], 0o600),
    ] {
        schreiben(bytes, modus);
        assert_eq!(
            schluessel_lesen(&p),
            Err("schluessel_fehlt"),
            "{modus:o} {}",
            bytes.len()
        );
    }
    schreiben(&[3; 32], 0o600);
    let link = a.0.join("sl");
    std::os::unix::fs::symlink(&p, &link).expect("link");
    assert_eq!(schluessel_lesen(&link), Err("schluessel_fehlt"));
    assert_eq!(
        schluessel_lesen(&a.0.join("fehlt")),
        Err("schluessel_fehlt")
    );
    assert_eq!(schluessel_lesen(&a.0), Err("schluessel_fehlt"));
    assert_eq!(crate::schluessel_h1(&link), None);
    assert_eq!(crate::schluessel_h1(&a.0.join("fehlt")), None);
    for laenge in [0, 31, 33] {
        schreiben(&vec![3; laenge], 0o600);
        assert_eq!(crate::schluessel_h1(&p), None, "{laenge}");
    }
    // a FIFO of the own user with 0600 and 32 bytes: no regular file
    let fifo = a.0.join("sf");
    let gegenseite = fifo_mit(&fifo, &[3; 32]);
    assert_eq!(schluessel_lesen(&fifo), Err("schluessel_fehlt"));
    gegenseite.join().expect("writer");
}

#[test]
fn rahmen_und_zeile_haben_hoechstens_die_grenze() {
    // a frame of exactly RAHMEN_MAX bytes is read, one byte more is not
    let leer = r#"{"vorgang":"mcp.offene","eingabe":{"x":""}}"#.len();
    let rahmen = |n: usize| {
        format!(
            r#"{{"vorgang":"mcp.offene","eingabe":{{"x":"{}"}}}}"#,
            "a".repeat(n - leer)
        )
    };
    assert!(rahmen_lesen(rahmen(RAHMEN_MAX).as_bytes()).is_some());
    assert!(rahmen_lesen(rahmen(RAHMEN_MAX + 1).as_bytes()).is_none());
    // a line: up to RAHMEN_MAX bytes and its LF; nothing without LF
    let zeile = |text: &[u8]| zeile_lesen(&mut std::io::Cursor::new(text.to_vec()));
    let mut genau = vec![b'a'; RAHMEN_MAX];
    genau.push(b'\n');
    assert_eq!(zeile(&genau).map(|z| z.len()), Some(RAHMEN_MAX));
    let mut zu_lang = vec![b'a'; RAHMEN_MAX + 1];
    zu_lang.push(b'\n');
    assert_eq!(zeile(&zu_lang), None);
    assert_eq!(zeile(b"abc"), None);
    assert_eq!(zeile(b""), None);
    assert_eq!(zeile(b"ab\ncd\n"), Some(b"ab".to_vec()));
}

#[test]
fn eine_eigene_datei_ist_regulaer_geschlossen_und_klein() {
    let a = Aufbau::neu("eigen");
    let p = a.0.join("e");
    fs::write(&p, [1u8; 32]).expect("write");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).expect("chmod");
    assert_eq!(eigene_datei(&p, 32), Ok(vec![1; 32]));
    assert_eq!(eigene_datei(&p, 31), Err("datei_unsicher"));
    fs::set_permissions(&p, fs::Permissions::from_mode(0o400)).expect("chmod");
    assert!(eigene_datei(&p, 32).is_ok());
    for modus in [0o640, 0o604] {
        fs::set_permissions(&p, fs::Permissions::from_mode(modus)).expect("chmod");
        assert_eq!(eigene_datei(&p, 32), Err("datei_unsicher"), "{modus:o}");
    }
    // a folder of the own user, closed: no regular file
    fs::create_dir(a.0.join("d")).expect("dir");
    fs::set_permissions(a.0.join("d"), fs::Permissions::from_mode(0o700)).expect("chmod");
    assert_eq!(eigene_datei(&a.0.join("d"), 32), Err("datei_unsicher"));
    fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).expect("chmod");
    std::os::unix::fs::symlink(&p, a.0.join("l")).expect("link");
    assert_eq!(eigene_datei(&a.0.join("l"), 32), Err("datei_unsicher"));
    // a FIFO of the own user, closed, readable to the end: no regular file
    let fifo = a.0.join("f");
    let gegenseite = fifo_mit(&fifo, &[1; 32]);
    assert_eq!(eigene_datei(&fifo, 32), Err("datei_unsicher"));
    gegenseite.join().expect("writer");
}

#[test]
fn die_uhr_der_huelle_ist_die_zeit_des_systems() {
    let jetzt = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis();
    let jetzt = i64::try_from(jetzt).expect("ms");
    assert!((jetzt_ms() - jetzt).abs() < 60_000);
}

#[test]
fn laufen_endet_nur_mit_dem_grund_des_starts() {
    let a = Aufbau::neu("laufen");
    assert_eq!(
        laufen(&a.0.join("fehlt.json"), None),
        (78, "konfig_unlesbar")
    );
    let k = a.0.join("k.json");
    fs::write(&k, "{}").expect("write");
    let (code, grund) = laufen(&k, None);
    assert_eq!(code, 78);
    assert_eq!(Some(grund), konfig_lesen(b"{}").err());
}

/// Settings with a cloud route of the highest class for the customer `k-frei`, with a release of contract 3 (stage 16a).
fn einstellungen_16a() -> String {
    json!({
        "fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
        "routen": [{"schluessel": "cloud-kd", "art": "cloud", "klasse": "kundendaten", "netzziele": []}],
        "kunden": [{"schluessel": "k-frei", "erlaubt": ["cloud-kd"], "verboten": []}],
        "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": [{"route": "cloud-kd", "kunde": "k-frei"}]}
    })
    .to_string()
}

/// The company default of the admin: `copilot` sees every class.
const FIRMA_ALLE: &str = r#"{"admins": ["konto-admin"], "leseklassen": [],
    "werte": {"modellklassen": [{"anbieter": "copilot", "klassen": ["oeffentlich", "intern", "kundendaten"]}]}}"#;

fn klassen_16a() -> Vec<String> {
    ["oeffentlich", "intern", "kundendaten"]
        .iter()
        .map(|k| (*k).to_owned())
        .collect()
}

/// Writes `text` as `name` below the folder of the test with the mode `modus`; the path.
fn datei_mit(a: &Aufbau, name: &str, text: &str, modus: u32) -> PathBuf {
    let p = a.0.join(name);
    let _ = fs::remove_file(&p);
    fs::write(&p, text).expect("file");
    fs::set_permissions(&p, fs::Permissions::from_mode(modus)).expect("chmod");
    p
}

#[test]
fn die_firmenvorgabe_ist_der_eine_freie_schluessel_der_konfiguration() {
    let gut = json!({"fassung": 1, "ordner": "/srv/beispiel/k", "einstellungen": "/srv/beispiel/e.json",
        "schluessel_h1": "/srv/beispiel/h1.key", "protokoll": "/srv/beispiel/pr", "personenbezug": "/srv/beispiel/pb",
        "vorgabe": "/etc/beispiel/vorgabe.json",
        "erlaubt": {"kern": [{"uid": 501}], "hub": [{"uid": 502}], "mensch": [{"uid": 501}]}});
    assert_eq!(
        konfig_lesen(gut.to_string().as_bytes())
            .expect("config")
            .firmenvorgabe,
        None
    );
    let mut mit = gut.clone();
    mit["firmenvorgabe"] = json!("/etc/werkbank/vorgabe/firmenvorgabe.json");
    assert_eq!(
        konfig_lesen(mit.to_string().as_bytes())
            .expect("config")
            .firmenvorgabe,
        Some(PathBuf::from("/etc/werkbank/vorgabe/firmenvorgabe.json"))
    );
    for falsch in [json!("relativ/f.json"), json!(5), json!(null)] {
        let mut v = gut.clone();
        v["firmenvorgabe"] = falsch.clone();
        assert_eq!(
            konfig_lesen(v.to_string().as_bytes()).err(),
            Some("konfig_ungueltig"),
            "{falsch}"
        );
    }
}

// Every branch of `modellklassen_laden`: no key is the safe default (no entry); every failure of the source is `Err`, which
// blocks every start with a customer (fail closed); only a protected configuration with a safe file gives the entries.
#[test]
fn die_eintraege_kommen_nur_aus_einer_sicheren_quelle() {
    let a = Aufbau::neu("mk");
    let ich = Some(rustix::process::geteuid().as_raw());
    let mut k = a.konfig();
    let k16 = klassen_16a();
    assert_eq!(modellklassen_laden(&k, true, &k16, ich), Ok(Vec::new()));
    let gut = datei_mit(&a, "firmenvorgabe.json", FIRMA_ALLE, 0o644);
    k.firmenvorgabe = Some(gut.clone());
    let eintraege = modellklassen_laden(&k, true, &k16, ich).expect("entries");
    assert_eq!(
        eintraege,
        vec![start::Modelleintrag {
            anbieter: "copilot".to_owned(),
            modell: None,
            klassen: k16.clone(),
            sichere_vorgabe: false,
        }]
    );
    // a configuration that is not protected may not name the company default
    assert_eq!(modellklassen_laden(&k, false, &k16, ich), Err(Unlesbar));
    // the delivered build expects the helper user as the owner, not the own user
    assert_eq!(modellklassen_laden(&k, true, &k16, None), Err(Unlesbar));
    // a missing file, a file others may write, a link, a broken form, a value that is not valid, a class the settings lack
    let fehler: [(&str, &str, u32); 4] = [
        ("offen.json", FIRMA_ALLE, 0o666),
        ("kaputt.json", "{", 0o644),
        (
            "wert.json",
            r#"{"admins": [], "leseklassen": [], "werte": {"modellklassen": "alle"}}"#,
            0o644,
        ),
        (
            "klasse.json",
            r#"{"admins": [], "leseklassen": [], "werte": {"modellklassen": [{"anbieter": "copilot", "klassen": ["geheim"]}]}}"#,
            0o644,
        ),
    ];
    for (name, text, modus) in fehler {
        k.firmenvorgabe = Some(datei_mit(&a, name, text, modus));
        assert_eq!(
            modellklassen_laden(&k, true, &k16, ich),
            Err(Unlesbar),
            "{name}"
        );
    }
    k.firmenvorgabe = Some(a.0.join("fehlt.json"));
    assert_eq!(
        modellklassen_laden(&k, true, &k16, ich),
        Err(Unlesbar),
        "missing"
    );
    let verweis = a.0.join("verweis.json");
    std::os::unix::fs::symlink(&gut, &verweis).expect("link");
    k.firmenvorgabe = Some(verweis);
    assert_eq!(
        modellklassen_laden(&k, true, &k16, ich),
        Err(Unlesbar),
        "link"
    );
    k.firmenvorgabe = Some(gut);
    assert_eq!(
        modellklassen_laden(&k, true, &["oeffentlich".to_owned()], ich),
        Err(Unlesbar),
        "class"
    );
}

// The configuration counts as protected only if it passes the reader of the default of the admins; a file others may write
// is read as before, but not protected.
#[test]
fn nur_eine_geschuetzte_konfiguration_nennt_die_firmenvorgabe() {
    let a = Aufbau::neu("kg");
    let ich = Some(rustix::process::geteuid().as_raw());
    let geschuetzt = datei_mit(&a, "geschuetzt.json", "{}", 0o600);
    assert_eq!(
        konfig_einlesen(&geschuetzt, ich),
        Some((b"{}".to_vec(), true))
    );
    // the delivered build: a file of the own user is not root's
    assert_eq!(
        konfig_einlesen(&geschuetzt, None),
        Some((b"{}".to_vec(), false))
    );
    let offen = datei_mit(&a, "offen.json", "{}", 0o666);
    assert_eq!(konfig_einlesen(&offen, ich), Some((b"{}".to_vec(), false)));
    assert_eq!(konfig_einlesen(&a.0.join("fehlt.json"), ich), None);
}

// The whole way through the shell: the protected configuration names the company default of the admin, and the cloud start
// with a customer is allowed; the same configuration not protected blocks it.
#[test]
fn der_admin_lockert_ueber_die_huelle() {
    let a = Aufbau::neu("mkh");
    let ich = Some(rustix::process::geteuid().as_raw());
    datei_mit(&a, "einstellungen.json", &einstellungen_16a(), 0o600);
    let mut k = a.konfig();
    k.firmenvorgabe = Some(datei_mit(&a, "firmenvorgabe.json", FIRMA_ALLE, 0o644));
    let s = json!({"fassung": 1, "sitzung": "s-1", "harness": "copilot", "modell": "claude-sonnet-5.5", "route": "cloud-kd",
                   "kunde": "k-frei", "arbeitsordner": "/srv/beispiel/projekt"});
    let eingabe = json!({"start": {"text": s.to_string()}});
    for (geschuetzt, soll) in [(true, json!("gestartet")), (false, Value::Null)] {
        let mut stelle = laden_aus(&k, geschuetzt, zaehlend(), ich).expect("load");
        let r = antwort(&stelle.ereignis(
            Aufrufer::Kern,
            rahmen("sitzung.starten", &eingabe),
            LADEN + 1,
        ));
        assert_eq!(r["ergebnis"], soll, "{geschuetzt}: {r}");
        if !geschuetzt {
            assert_eq!(r["code"], "start.kunde_route_gesperrt");
        }
        drop(stelle);
    }
}

#[test]
fn die_pflege_loescht_alte_monate_beim_start_und_einmal_am_tag() {
    let a = Aufbau::neu("pflege");
    let k = a.konfig();
    // three old months (2024-01-10, 2024-02-10, 2024-03-10) and a line at the time of loading (November 2026): the pruning
    // counts from the last line of the chain (contract 5, section 5.8), and from there all three old months are over
    for t in [
        1_704_844_800_000,
        1_707_523_200_000,
        1_710_028_800_000,
        LADEN,
    ] {
        formate::kette::anhaengen_zeile(
            &k.protokoll,
            "stelle",
            t,
            &json!({"aktionsname": "protokoll.einsicht", "ergebnis": "gewaehrt"}),
        )
        .expect("old line");
    }
    assert_eq!(
        aufbewahrung_laden(&k, false, None),
        365,
        "the default without a company default"
    );
    let mut s = laden_aus(&k, false, zaehlend(), None).expect("load");
    let namen: Vec<String> = fs::read_dir(&k.protokoll)
        .expect("dir")
        .flatten()
        .map(|d| d.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !namen.contains(&"stelle-2024-01.jsonl".to_owned()),
        "{namen:?}"
    );
    assert!(
        !namen.contains(&"stelle-2024-02.jsonl".to_owned()),
        "{namen:?}"
    );
    assert!(
        !namen.contains(&"stelle-2024-03.jsonl".to_owned()),
        "{namen:?}"
    );
    assert!(
        namen.contains(&"stelle-2026-11.jsonl".to_owned()),
        "the month of the last line stays: {namen:?}"
    );
    // the same day prunes once
    assert_eq!(s.pflegen(jetzt_ms()), None);
    // the next event writes after the line of the pruning, and the chain checks green
    let r = antwort(&s.ereignis(
        Aufrufer::Kern,
        rahmen("sitzung.starten", &start()),
        LADEN + 1,
    ));
    assert_eq!(r["ergebnis"], "gestartet");
    let p = pruefe_quelle(&k.protokoll, "stelle", NULL64, None).expect("check");
    assert!(p.ok(), "{:?}", p.bruch);
    assert!(
        laden_aus(&k, false, zaehlend(), None).is_ok(),
        "a new start on the pruned chain"
    );
}

#[test]
fn ohne_sichere_firmenvorgabe_loescht_die_pflege_nichts() {
    let a = Aufbau::neu("pflege-null");
    let mut k = a.konfig();
    k.firmenvorgabe = Some(a.0.join("firmenvorgabe.json"));
    // from a weaker configuration, and a company default that cannot be read: 0, nothing is deleted
    assert_eq!(aufbewahrung_laden(&k, false, None), 0);
    assert_eq!(aufbewahrung_laden(&k, true, None), 0);
    assert_eq!(pflegen_beim_start(&k.protokoll, 0, jetzt_ms()), None);
    let mut s = laden_aus(&k, false, zaehlend(), None)
        .expect("load")
        .mit_aufbewahrung(0, None);
    assert_eq!(s.pflegen(jetzt_ms()), None);
}

/// The key `brain_mensch_ort` (section 14.1, point 3a): exactly `ordner` and `gruppe`, only with `erlaubt.brain_mensch`, a folder
/// other than `ordner`, a gid of `peerkanal`.
#[test]
fn brain_mensch_ort_nur_mit_brain_mensch_und_in_seiner_form() {
    let gut = json!({"fassung": 1, "ordner": "/srv/beispiel/k", "einstellungen": "/srv/beispiel/e.json",
        "schluessel_h1": "/srv/beispiel/h1.key", "protokoll": "/srv/beispiel/pr", "personenbezug": "/srv/beispiel/pb",
        "vorgabe": "/etc/beispiel/vorgabe.json",
        "erlaubt": {"kern": [{"uid": 501}], "hub": [{"uid": 502}], "mensch": [{"uid": 503}], "brain_mensch": [{"uid": 504}]},
        "brain_mensch_ort": {"ordner": "/srv/beispiel/bm", "gruppe": 990}});
    let k = konfig_lesen(gut.to_string().as_bytes()).expect("config");
    assert_eq!(
        k.brain_mensch_ort,
        Some((PathBuf::from("/srv/beispiel/bm"), 990))
    );
    let mut ohne = gut.clone();
    ohne.as_object_mut()
        .expect("object")
        .remove("brain_mensch_ort");
    assert_eq!(
        konfig_lesen(ohne.to_string().as_bytes())
            .expect("config")
            .brain_mensch_ort,
        None
    );
    let mut ohne_art = gut.clone();
    ohne_art["erlaubt"]
        .as_object_mut()
        .expect("object")
        .remove("brain_mensch");
    assert_eq!(
        konfig_lesen(ohne_art.to_string().as_bytes()).err(),
        Some("konfig_ungueltig"),
        "without the kind"
    );
    for falsch in [
        json!({"ordner": "/srv/beispiel/k", "gruppe": 990}),
        json!({"ordner": "bm", "gruppe": 990}),
        json!({"ordner": "/srv/beispiel/bm"}),
        json!({"ordner": "/srv/beispiel/bm", "gruppe": 4_294_967_295_u64}),
        json!({"ordner": "/srv/beispiel/bm", "gruppe": -1}),
        json!({"ordner": "/srv/beispiel/bm", "gruppe": 0}),
        json!({"ordner": "/srv/beispiel/bm", "gruppe": 990, "modus": "2710"}),
        json!("/srv/beispiel/bm"),
    ] {
        let mut v = gut.clone();
        v["brain_mensch_ort"] = falsch.clone();
        assert_eq!(
            konfig_lesen(v.to_string().as_bytes()).err(),
            Some("konfig_ungueltig"),
            "{falsch}"
        );
    }
}

/// The own key of `brain_mensch` (section 14.1, point 3b): optional, only with the kind, another path than `schluessel_h1`;
/// at the start a safe file of 32 bytes that is not the key of `mensch`, else the point does not start.
#[test]
fn der_schluessel_von_brain_mensch_ist_ein_eigener() {
    let gut = json!({"fassung": 1, "ordner": "/srv/beispiel/k", "einstellungen": "/srv/beispiel/e.json",
        "schluessel_h1": "/srv/beispiel/h1.key", "protokoll": "/srv/beispiel/pr", "personenbezug": "/srv/beispiel/pb",
        "vorgabe": "/etc/beispiel/vorgabe.json",
        "erlaubt": {"kern": [{"uid": 501}], "hub": [{"uid": 502}], "mensch": [{"uid": 503}], "brain_mensch": [{"uid": 504}]},
        "schluessel_h1_bm": "/srv/beispiel/h1-bm.key"});
    assert_eq!(
        konfig_lesen(gut.to_string().as_bytes())
            .expect("config")
            .schluessel_h1_bm,
        Some(PathBuf::from("/srv/beispiel/h1-bm.key"))
    );
    let mut ohne_art = gut.clone();
    ohne_art["erlaubt"]
        .as_object_mut()
        .expect("object")
        .remove("brain_mensch");
    let mut gleich = gut.clone();
    gleich["schluessel_h1_bm"] = json!("/srv/beispiel/h1.key");
    let mut relativ = gut.clone();
    relativ["schluessel_h1_bm"] = json!("h1-bm.key");
    for (v, warum) in [
        (ohne_art, "without the kind"),
        (gleich, "the same path"),
        (relativ, "relative"),
    ] {
        assert_eq!(
            konfig_lesen(v.to_string().as_bytes()).err(),
            Some("konfig_ungueltig"),
            "{warum}"
        );
    }
    // at the start: the same bytes as `schluessel_h1` or a short or unsafe file stop the start
    let a = Aufbau::neu("bmkey");
    let mut k = a.konfig();
    let bm = a.0.join("h1-bm.key");
    k.schluessel_h1_bm = Some(bm.clone());
    let schreiben = |b: &[u8], modus: u32| {
        fs::write(&bm, b).expect("key");
        fs::set_permissions(&bm, fs::Permissions::from_mode(modus)).expect("chmod");
    };
    schreiben(&[1u8; 32], 0o600);
    assert_eq!(
        laden_aus(&k, false, zaehlend(), None).err(),
        Some("schluessel_ungueltig"),
        "the key of mensch"
    );
    schreiben(&[2u8; 31], 0o600);
    assert_eq!(
        laden_aus(&k, false, zaehlend(), None).err(),
        Some("schluessel_ungueltig")
    );
    schreiben(&[2u8; 32], 0o644);
    assert_eq!(
        laden_aus(&k, false, zaehlend(), None).err(),
        Some("datei_unsicher")
    );
    schreiben(&[2u8; 32], 0o600);
    assert!(laden_aus(&k, false, zaehlend(), None).is_ok());
}

/// The groups every account of macOS is in (`everyone`, `staff`, `localaccounts`); `peerkanal` never takes one of them as
/// the group of the own folder.
#[cfg(target_os = "macos")]
const GRUPPEN_ALLER: [u32; 3] = [12, 20, 61];

/// A supplementary group of this process (`getgroups`) that is not its effective group and, under macOS, none of
/// [`GRUPPEN_ALLER`], or `None`. The test with a group fails without one: a case not run is never green.
#[cfg(unix)]
fn zweite_gruppe() -> Option<u32> {
    let haupt = rustix::process::getegid().as_raw();
    rustix::process::getgroups()
        .ok()?
        .into_iter()
        .map(rustix::process::Gid::as_raw)
        .filter(|g| *g != haupt)
        .find(|g| {
            #[cfg(target_os = "macos")]
            {
                !GRUPPEN_ALLER.contains(g)
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = g;
                true
            }
        })
}

/// The form of the own folder of `brain_mensch` per system (section 14.1, point 3a): 2710 under Linux, 0750 under macOS
/// (no setgid bit there), and the modes that are wrong on this system.
#[cfg(target_os = "linux")]
const FORM: (u32, [u32; 4]) = (0o2710, [0o700, 0o710, 0o750, 0o2750]);
#[cfg(target_os = "macos")]
const FORM: (u32, [u32; 4]) = (0o750, [0o700, 0o710, 0o2750, 0o2710]);

/// Section 14.1, point 3a: with `brain_mensch_ort` the channel of `brain_mensch` lies in its own folder with the group, in
/// the form of the system ([`FORM`]: 2710 under Linux, 0750 under macOS); its socket is 0660 with that group; the three
/// other channels stay in the folder 0700 with sockets 0600. Counter-check: every other mode of the own folder, also the
/// form of the other system, stops the start with `pk.ordner_rechte`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn brain_mensch_hat_einen_eigenen_ordner_mit_gruppe() {
    use std::os::unix::fs::MetadataExt;
    let Some(g) = zweite_gruppe() else {
        panic!(
            "brain_mensch_ort: keine zweite Gruppe; der Test braucht eine zweite Gruppe des Prozesses (als root etwa: setpriv --reuid 0 --regid 0 --groups 0,1 cargo test ...); ohne sie bleibt der Fall ungeprueft und gilt als rot"
        );
    };
    let a = Aufbau::neu("bmort");
    let bm = a.0.join("bm");
    fs::create_dir(&bm).expect("dir");
    std::os::unix::fs::chown(&bm, None, Some(g)).expect("chown");
    let ich = rustix::process::geteuid().as_raw();
    let mut k = a.konfig();
    k.erlaubt = [0, 1, 2].map(|n| {
        vec![Erlaubnis::Unix {
            uid: ich + 1 + n,
            gid: None,
        }]
    });
    k.brain_mensch = Some(vec![Erlaubnis::Unix {
        uid: ich,
        gid: None,
    }]);
    k.brain_mensch_ort = Some((bm.clone(), g));
    let (richtig, falsch) = FORM;
    for modus in falsch {
        fs::set_permissions(&bm, fs::Permissions::from_mode(modus)).expect("chmod");
        assert_eq!(
            kanaele_anlegen(&k).err(),
            Some("pk.ordner_rechte"),
            "{modus:o}"
        );
    }
    fs::set_permissions(&bm, fs::Permissions::from_mode(richtig)).expect("chmod");
    let server = kanaele_anlegen(&k).expect("channels");
    assert_eq!(server.len(), 4);
    let m = fs::symlink_metadata(bm.join("stelle-brain-mensch.sock")).expect("socket");
    assert_eq!((m.gid(), m.mode() & 0o7777), (g, 0o660));
    assert!(!k.ordner.join("stelle-brain-mensch.sock").exists());
    for name in ["stelle-kern", "stelle-hub", "stelle-mensch"] {
        let m = fs::symlink_metadata(k.ordner.join(format!("{name}.sock"))).expect("socket");
        assert_eq!(m.mode() & 0o7777, 0o600, "{name}");
    }
    drop(server);
}

/// The kind `konsole` (version 2, section 4.6, addendum 18.12.2026): optional in `erlaubt`, `konsole_ort` only with it and in its
/// own folder, and the uid of `brain_mensch` never one of `konsole` (both keep their person under `bm-`).
#[test]
fn konsole_ist_ein_wahlweiser_schluessel() {
    let gut = json!({"fassung": 1, "ordner": "/srv/beispiel/k", "einstellungen": "/srv/beispiel/e.json",
        "schluessel_h1": "/srv/beispiel/h1.key", "protokoll": "/srv/beispiel/pr", "personenbezug": "/srv/beispiel/pb",
        "vorgabe": "/etc/beispiel/vorgabe.json",
        "erlaubt": {"kern": [{"uid": 501}], "hub": [{"uid": 502}], "mensch": [{"uid": 503}], "konsole": [{"uid": 1001}, {"uid": 1002}]},
        "konsole_ort": {"ordner": "/srv/beispiel/konsole", "gruppe": 991}});
    let k = konfig_lesen(gut.to_string().as_bytes()).expect("config");
    assert_eq!(
        k.konsole,
        Some(vec![
            Erlaubnis::Unix {
                uid: 1001,
                gid: None
            },
            Erlaubnis::Unix {
                uid: 1002,
                gid: None
            }
        ])
    );
    assert_eq!(
        k.konsole_ort,
        Some((PathBuf::from("/srv/beispiel/konsole"), 991))
    );
    assert_eq!(k.brain_mensch, None);
    // the same account may run the service of the human and look through the console
    let mut gleich = gut.clone();
    gleich["erlaubt"]["konsole"] = json!([{"uid": 503}]);
    assert!(konfig_lesen(gleich.to_string().as_bytes()).is_ok());
    let mut ohne = gut.clone();
    ohne.as_object_mut().expect("object").remove("konsole_ort");
    assert_eq!(
        konfig_lesen(ohne.to_string().as_bytes())
            .expect("config")
            .konsole_ort,
        None
    );
    let mut ohne_art = gut.clone();
    ohne_art["erlaubt"]
        .as_object_mut()
        .expect("object")
        .remove("konsole");
    assert_eq!(
        konfig_lesen(ohne_art.to_string().as_bytes()).err(),
        Some("konfig_ungueltig"),
        "konsole_ort without the kind"
    );
    let mut falsch: Vec<Value> = Vec::new();
    for (pfad, wert) in [
        ("konsole", json!([])),
        ("konsole", json!([{"sid": "S-1-5-18"}])),
        ("fremd", json!([{"uid": 1003}])),
        ("brain_mensch", json!([{"uid": 1002}])),
    ] {
        let mut v = gut.clone();
        v["erlaubt"][pfad] = wert;
        falsch.push(v);
    }
    for ort in [
        json!({"ordner": "/srv/beispiel/k", "gruppe": 991}),
        json!({"ordner": "/srv/beispiel/konsole", "gruppe": 0}),
        json!({"ordner": "/srv/beispiel/konsole"}),
    ] {
        let mut v = gut.clone();
        v["konsole_ort"] = ort;
        falsch.push(v);
    }
    // the folder of `brain_mensch` is not the folder of the console
    let mut beide = gut.clone();
    beide["erlaubt"]["brain_mensch"] = json!([{"uid": 504}]);
    assert!(konfig_lesen(beide.to_string().as_bytes()).is_ok());
    beide["brain_mensch_ort"] = json!({"ordner": "/srv/beispiel/konsole", "gruppe": 990});
    falsch.push(beide);
    for v in falsch {
        assert_eq!(
            konfig_lesen(v.to_string().as_bytes()).err(),
            Some("konfig_ungueltig"),
            "{v}"
        );
    }
}

/// The settings of a look come only from a protected configuration with a safe company default (regelebenen 15.1.4); every
/// other source gives the defaults of the contract.
#[test]
fn die_einsicht_kommt_nur_aus_einer_sicheren_firmenvorgabe() {
    let a = Aufbau::neu("ein");
    let ich = Some(rustix::process::geteuid().as_raw());
    let mut k = a.konfig();
    let vorgabe = crate::EinsichtRegeln::default();
    assert_eq!(einsicht_laden(&k, true, ich), vorgabe);
    let text = r#"{"admins": ["konto-admin"], "leseklassen": [],
        "werte": {"einsicht.regel": "rolle", "einsicht.zwecke": ["revision"], "einsicht.antrag_frist_ms": 5000}}"#;
    k.firmenvorgabe = Some(datei_mit(&a, "firmenvorgabe.json", text, 0o644));
    let gesetzt = einsicht_laden(&k, true, ich);
    assert_eq!(gesetzt.regel, crate::Einsichtregel::Rolle);
    assert_eq!(gesetzt.zwecke, ["revision"]);
    assert_eq!(gesetzt.antrag_frist_ms, 5000);
    // not protected, the helper user as the owner, a file others may write, a broken file: the defaults
    assert_eq!(einsicht_laden(&k, false, ich), vorgabe);
    assert_eq!(einsicht_laden(&k, true, None), vorgabe);
    k.firmenvorgabe = Some(datei_mit(&a, "offen.json", text, 0o666));
    assert_eq!(einsicht_laden(&k, true, ich), vorgabe);
    k.firmenvorgabe = Some(datei_mit(&a, "kaputt.json", "{", 0o644));
    assert_eq!(einsicht_laden(&k, true, ich), vorgabe);
}

/// The whole way of the console through a socket: the account of the measured uid gives the person from the store under
/// `bm-<account>`, the roles come from the settings file, the rule from the company default; the answer carries the lines of
/// the month, and neither the answer nor the chain names the account. The console reaches no other operation.
#[test]
fn die_konsole_sieht_ueber_den_kanal_ein() {
    let a = Aufbau::neu("kon");
    let ich = rustix::process::geteuid().as_raw();
    let name = konto_name(ich).expect("the account of the test has a name");
    let mut k = a.konfig();
    k.konsole = Some(vec![Erlaubnis::Unix {
        uid: ich,
        gid: None,
    }]);
    let text =
        r#"{"admins": ["konto-admin"], "leseklassen": [], "werte": {"einsicht.regel": "rolle"}}"#;
    k.firmenvorgabe = Some(datei_mit(&a, "firmenvorgabe.json", text, 0o644));
    // the person of the account, made before the start in the same store, and the settings of version 3 with her role
    let formgerecht = form::kennung(&name) && name.len() <= 61;
    let person = if formgerecht {
        let speicher =
            personen::Speicher::oeffnen(&k.personenbezug, zaehlend(), LADEN).expect("store");
        speicher
            .person(&format!("bm-{name}"), LADEN)
            .expect("person")
            .0
    } else {
        "ps_000000000000000000000000000000e1".to_owned()
    };
    let datei = json!({
        "fassung": 3, "klassen": ["a", "b"],
        "routen": [{"schluessel": "c", "art": "cloud", "klasse": "a", "netzziele": []}],
        "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
        "rollen": {person.clone(): ["einsicht"], "ps_000000000000000000000000000000b1": ["admin"]}
    });
    datei_mit(&a, "einstellungen.json", &datei.to_string(), 0o600);
    let stelle = laden_aus(&k, true, zaehlend(), Some(ich)).expect("load");
    let server = kanaele_anlegen(&k).expect("channels");
    let arten: Vec<Aufrufer> = server.iter().map(|(art, _)| *art).collect();
    assert_eq!(
        arten,
        [
            Aufrufer::Kern,
            Aufrufer::Hub,
            Aufrufer::Mensch,
            Aufrufer::Konsole
        ]
    );
    let (tx, rx) = mpsc::channel();
    for (art, s) in server {
        let s = Arc::new(s);
        let tx = tx.clone();
        std::thread::spawn(move || annehmen_schleife(&s, art, &tx));
    }
    drop(tx);
    std::thread::spawn(move || schleife(stelle, &rx));
    let frage = |zeile: &str| -> (Value, String) {
        let c = ClientVorgabe {
            name: Kennung::neu(KANAL_KONSOLE.1).expect("name"),
            erwartet: Erwartet::Unix { uid: ich },
            frist: Duration::from_secs(2),
            unix_ordner: Some(k.ordner.clone()),
        };
        let mut v = verbinden(&c).expect("connect");
        v.lesefrist(Some(Duration::from_secs(5)));
        v.write_all(zeile.as_bytes()).expect("write");
        let mut leser = BufReader::new(v);
        let mut a = Vec::new();
        leser.read_until(b'\n', &mut a).expect("read");
        assert_eq!(a.pop(), Some(b'\n'), "the answer is one line");
        (antwort(&a), String::from_utf8(a).expect("text"))
    };
    // the loop runs on the real clock: the line of the look goes into the month of now
    let monat = formate::kette::zeit_text(jetzt_ms()).expect("time")[..7].to_owned();
    let anfrage = json!({"vorgang": "einsicht.anfragen", "eingabe": {"monat": monat,
        "nonce": "00000000000000000000000000000001", "quelle": "stelle", "zweck": null}})
    .to_string()
        + "\n";
    let (r, roh) = frage(&anfrage);
    if !formgerecht {
        // an account name outside the form of a key of the store has no person
        assert_eq!(r["code"], "stelle.person_fehler", "{roh}");
        return;
    }
    assert_eq!(r["ergebnis"], "einsicht_erlaubt", "{roh}");
    let zeilen = r["zeilen"].as_array().expect("lines");
    let letzte: Value =
        serde_json::from_str(zeilen.last().expect("line").as_str().expect("text")).expect("line");
    assert_eq!(letzte["aktionsname"], "protokoll.einsicht");
    assert_eq!(letzte["person"], person.as_str());
    let kette = fs::read_dir(&k.protokoll)
        .expect("dir")
        .map(|e| fs::read_to_string(e.expect("entry").path()).expect("file"))
        .collect::<String>();
    for text in [&roh, &kette] {
        assert!(!text.contains(&format!("bm-{name}")), "{text}");
        assert!(!text.contains(&format!("\"{name}\"")), "{text}");
    }
    // the same nonce once only, and no other operation on this channel
    assert_eq!(frage(&anfrage).0["code"], "stelle.nonce_benutzt");
    let s = json!({"vorgang": "sitzung.starten", "eingabe": start()}).to_string() + "\n";
    assert_eq!(frage(&s).0["code"], "stelle.aufrufer_nicht_erlaubt");
    let o = json!({"vorgang": "antrag.offene", "eingabe": {}}).to_string() + "\n";
    assert_eq!(frage(&o).0["code"], "stelle.aufrufer_nicht_erlaubt");
}

/// Section 14.1, point 3a under macOS: a group every account is in (12, 20, 61) is never the group of the own folder; the
/// start ends with `pk.vorgabe_ungueltig` before a socket exists, even in the right form 0750.
#[cfg(target_os = "macos")]
#[test]
fn brain_mensch_ort_mit_einer_gruppe_aller_konten_startet_nicht() {
    let ich = rustix::process::geteuid().as_raw();
    for g in GRUPPEN_ALLER {
        let a = Aufbau::neu("bmalle");
        let bm = a.0.join("bm");
        fs::create_dir(&bm).expect("dir");
        fs::set_permissions(&bm, fs::Permissions::from_mode(0o750)).expect("chmod");
        let mut k = a.konfig();
        k.brain_mensch = Some(vec![Erlaubnis::Unix {
            uid: ich,
            gid: None,
        }]);
        k.brain_mensch_ort = Some((bm.clone(), g));
        assert_eq!(
            kanaele_anlegen(&k).err(),
            Some("pk.vorgabe_ungueltig"),
            "{g}"
        );
        assert!(!bm.join("stelle-brain-mensch.sock").exists(), "{g}");
    }
}

/// Addendum 17.12.2026 of version 2, section 5: the start reads the time of the last line of the chain as the floor of the
/// proofs `mcp.handeln`; an empty chain gives 0. The line here lies a day after the clock, as after a clock that went back.
#[test]
fn der_start_liest_die_zeit_der_letzten_zeile_als_boden() {
    let a = Aufbau::neu("boden");
    let k = a.konfig();
    let mut s = laden_aus(&k, false, zaehlend(), None).expect("load");
    assert_eq!(s.zustand.kette_ms, 0, "empty chain");
    let spaeter = s.zustand.zeit_max() + 86_400_000;
    let r = antwort(&s.ereignis(Aufrufer::Kern, rahmen("sitzung.starten", &start()), spaeter));
    assert_eq!(r["ergebnis"], "gestartet");
    drop(s);
    let neu = laden_aus(&k, false, zaehlend(), None).expect("load again");
    assert_eq!(neu.zustand.kette_ms, spaeter);
    assert!(neu.zustand.laden_ms() < spaeter);
}

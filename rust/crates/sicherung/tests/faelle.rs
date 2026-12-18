//! Every visible case of `rust/spec/sicherung/faelle` runs against the code: the commands through `befehl::ausfuehren` on a
//! stand-in of the system in a scratch folder (Linux list, plus the rows `system.stelle` and `test.datenbank` of section 15),
//! the takeover cases through `rueckspiel::uebernehmen`. The stand-in checks modes, not owners: owners need root and stand
//! in the outside part. The steps of the kind `aussentest` that need a real enclosure, a network trap, `wb pruefen` or a
//! sign-in are listed in `AUSSEN` and not run here; every other step of those cases runs.
// The stand-in of the system checks Unix modes (Linux list, section 7.1); the classes under Windows are checked on the Windows
// test machine. So the runner builds only on Unix.
#![cfg(unix)]
#![allow(
    clippy::many_single_char_names,
    clippy::semicolon_if_nothing_returned,
    clippy::collapsible_if,
    clippy::naive_bytecount,
    unused_qualifications,
    clippy::print_stderr,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "a runner of data: short names for case, step and value, offsets and counts of the cases are small, the case it runs goes to stderr"
)]

mod gemeinsam;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use gemeinsam::{alle_faelle, b64, fall, hex};
use serde_json::{Value, json};
use sicherung::befehl::ausfuehren;
use sicherung::liste::{self, Art, Eigner, Klasse, Regel, Teil, Wurzel};
use sicherung::rueckspiel::{self, Dienst};
use sicherung::umgebung::{Aufbewahrung, Einstellungen, Umgebung};
use sicherung::wiederherstellen::{Auftrag, wiederherstellen};
use sicherung::{Bericht, Code, format};

/// Steps that need the real package, a network trap or a sign-in; they run in the outside tests (section 15).
const AUSSEN: [&str; 6] = [
    "agent_liest",
    "attrappe_zaehlen",
    "netz_aufrufe_zaehlen",
    "pruefen",
    "anmelden",
    "suchen_aussen",
];
const PERSON: &str = "anna-test";

struct Test {
    wurzel: PathBuf,
    jetzt: Cell<u64>,
    nonce: RefCell<Option<[u8; 24]>>,
    zaehler: Cell<u64>,
    erhoeht: bool,
    laeuft: bool,
    ohne_ort: bool,
    einstellungen: RefCell<Result<Einstellungen, Code>>,
}

fn regel_root(datei: u32, ordner: u32) -> Regel {
    Regel::Unix {
        eigner: Eigner::Name("root"),
        gruppe: Eigner::Name("root"),
        datei,
        ordner,
    }
}

impl Test {
    fn p(&self, s: &str) -> PathBuf {
        self.wurzel.join(s)
    }
}

impl Umgebung for Test {
    fn system(&self) -> &'static str {
        "linux"
    }
    fn produkt(&self) -> String {
        "werkbank 0.0.0-test".to_owned()
    }
    fn jetzt_ms(&self) -> u64 {
        self.jetzt.get()
    }
    fn zufall(&self, puffer: &mut [u8]) -> Result<(), Code> {
        if puffer.len() == 24 {
            if let Some(n) = self.nonce.borrow_mut().take() {
                puffer.copy_from_slice(&n);
                return Ok(());
            }
        }
        for b in puffer.iter_mut() {
            self.zaehler.set(
                self.zaehler
                    .get()
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407),
            );
            *b = (self.zaehler.get() >> 33) as u8;
        }
        Ok(())
    }
    fn erhoeht(&self) -> bool {
        self.erhoeht
    }
    fn liste(&self) -> Vec<Wurzel> {
        let mut l = liste::linux();
        l.push(liste::stelle(regel_root(0o600, 0o700), None));
        l.push(Wurzel {
            name: "test.datenbank",
            person: false,
            teile: vec![Teil {
                pfad: "index.sqlite",
                ganz: false,
                art: Art::Datei,
                regel: None,
            }],
            regel: regel_root(0o600, 0o700),
        });
        l
    }
    fn ort(&self, w: &Wurzel, person: Option<&str>) -> Option<PathBuf> {
        Some(self.p("betrieb").join(w.name).join(person.unwrap_or("-")))
    }
    fn personen(&self, _: &Wurzel) -> Vec<String> {
        vec![PERSON.to_owned()]
    }
    fn schluessel_ordner(&self) -> PathBuf {
        self.p("schluessel")
    }
    fn schluessel_rechte_ok(&self, datei: &Path) -> bool {
        modus(datei) == Some(0o600) && datei.parent().and_then(modus) == Some(0o700)
    }
    fn schluessel_rechte_setzen(&self, pfad: &Path, ordner: bool) -> Result<(), Code> {
        chmod(pfad, if ordner { 0o700 } else { 0o600 }).map_err(|()| Code::Intern)
    }
    fn einstellungen(&self) -> Result<Einstellungen, Code> {
        self.einstellungen.borrow().clone()
    }
    fn gesperrt(&self) -> Vec<PathBuf> {
        vec![self.p("agenten"), self.p("betrieb")]
    }
    fn pruefziel_vorgabe(&self) -> PathBuf {
        self.p("pruefziel")
    }
    fn quarantaene(&self) -> PathBuf {
        self.p("quarantaene")
    }
    fn stelle_ohne_ort(&self) -> bool {
        self.ohne_ort
    }
    fn betrieb_laeuft(&self) -> bool {
        self.laeuft
    }
    fn rechte_setzen(
        &self,
        pfad: &Path,
        regel: Regel,
        _: Option<&str>,
        ordner: bool,
    ) -> Result<(), Code> {
        let Regel::Unix {
            datei, ordner: om, ..
        } = regel
        else {
            return Err(Code::Rechte);
        };
        chmod(pfad, if ordner { om } else { datei }).map_err(|()| Code::Rechte)
    }
    fn rechte_pruefen(&self, pfad: &Path, regel: Regel, _: Option<&str>, ordner: bool) -> bool {
        let Regel::Unix {
            datei, ordner: om, ..
        } = regel
        else {
            return false;
        };
        modus(pfad) == Some(if ordner { om } else { datei })
    }
    fn rechte_verwaltung(&self, pfad: &Path, ordner: bool) -> Result<(), Code> {
        chmod(pfad, if ordner { 0o700 } else { 0o600 }).map_err(|()| Code::Intern)
    }
    fn rueckspiel_ablegen(
        &self,
        _: Klasse,
        _: Option<&str>,
        _: &[(String, Vec<u8>)],
    ) -> Result<(), Code> {
        Err(Code::Intern)
    }
}

fn modus(p: &Path) -> Option<u32> {
    fs::symlink_metadata(p)
        .ok()
        .map(|m| m.permissions().mode() & 0o7777)
}

fn chmod(p: &Path, m: u32) -> Result<(), ()> {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).map_err(|_| ())
}

fn schreiben(p: &Path, b: &[u8]) {
    fs::create_dir_all(p.parent().expect("parent")).expect("folder");
    fs::write(p, b).expect("write");
}

/// sha256 of every file below `o` by relative path.
fn stand(o: &Path) -> BTreeMap<String, String> {
    let mut aus = BTreeMap::new();
    let mut stapel = vec![o.to_path_buf()];
    while let Some(x) = stapel.pop() {
        let Ok(it) = fs::read_dir(&x) else { continue };
        for e in it.filter_map(Result::ok) {
            if e.path().is_dir() {
                stapel.push(e.path());
            } else {
                let r = e
                    .path()
                    .strip_prefix(o)
                    .expect("below")
                    .to_string_lossy()
                    .into_owned();
                // A writer of SQLite makes and removes its journal while the case runs: such a file is no state.
                if r.ends_with("-journal") || r.ends_with("-wal") || r.ends_with("-shm") {
                    continue;
                }
                let Ok(b) = fs::read(e.path()) else { continue };
                let h = if b.starts_with(liste::SQLITE_KOPF) {
                    zeilen_text(&e.path())
                } else {
                    format::sha256_hex(&b)
                };
                aus.insert(r, h);
            }
        }
    }
    aus
}

/// The state of a case while it runs.
struct Lauf {
    env: Test,
    name: String,
    erzeugt: Vec<PathBuf>,
    sicherungs_stand: BTreeMap<String, String>,
    ausgang: BTreeMap<String, String>,
    stelle_schluessel: [u8; 32],
    personen: BTreeMap<String, String>,
    geheimnis_g: Option<String>,
}

impl Lauf {
    fn neu(name: &str, al: &Value) -> Lauf {
        let wurzel = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("sicherung-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&wurzel);
        for o in [
            "ziel/lokal",
            "ziel/laufwerk",
            "ziel/server",
            "medium",
            "agenten",
            "betrieb",
        ] {
            fs::create_dir_all(wurzel.join(o)).expect("folder");
        }
        let env = Test {
            wurzel,
            jetzt: Cell::new(al["jetzt_ms"].as_u64().expect("jetzt_ms")),
            nonce: RefCell::new(None),
            zaehler: Cell::new(7),
            erhoeht: al["erhoeht"].as_bool().unwrap_or(true),
            laeuft: al["betrieb_laeuft"].as_bool().unwrap_or(false),
            ohne_ort: al["stelle_eingerichtet_ohne_ort"]
                .as_bool()
                .unwrap_or(false),
            einstellungen: RefCell::new(Ok(Einstellungen::default())),
        };
        let mut l = Lauf {
            env,
            name: name.to_owned(),
            erzeugt: Vec::new(),
            sicherungs_stand: BTreeMap::new(),
            ausgang: BTreeMap::new(),
            stelle_schluessel: [0x5a; 32],
            personen: BTreeMap::new(),
            geheimnis_g: al["geheimnis_g"].as_str().map(str::to_owned),
        };
        l.aufbauen(al);
        l
    }

    fn ort(&self, wurzel: &str, person: Option<&str>) -> PathBuf {
        let p = if wurzel.starts_with("person.") {
            Some(person.unwrap_or(PERSON))
        } else {
            None
        };
        self.env.p("betrieb").join(wurzel).join(p.unwrap_or("-"))
    }

    fn platz(&self, s: &str) -> PathBuf {
        if s == "@letzte" {
            return self.erzeugt.last().cloned().expect("a backup");
        }
        for (k, v) in [
            ("@ziel/", "ziel/"),
            ("@medium/", "medium/"),
            ("@agenten/", "agenten/"),
            ("@betrieb/", "betrieb/"),
        ] {
            if let Some(r) = s.strip_prefix(k) {
                if k == "@betrieb/" {
                    return self.ort(r, None);
                }
                if let Some((z, rest)) = r.split_once('/') {
                    if rest == "@letzte" {
                        return self.platz("@letzte");
                    }
                    return self.env.p(v).join(z).join(rest);
                }
                return self.env.p(v).join(r);
            }
        }
        match s {
            "@pruefziel" => self.env.pruefziel_vorgabe(),
            "@schluessel_ordner" => self.env.schluessel_ordner(),
            "@schluessel" => self.env.schluessel_ordner().join("schluessel"),
            _ => self.env.p(s.trim_start_matches('@')),
        }
    }

    fn wert_pfad(&self, v: &Value) -> Option<PathBuf> {
        match v {
            Value::String(s) if s.starts_with('@') => Some(self.platz(s)),
            Value::String(s) => Some(PathBuf::from(s)),
            _ => None,
        }
    }

    fn aufbauen(&mut self, al: &Value) {
        if let Some(t) = al["schluessel"].as_str() {
            let o = self.env.schluessel_ordner();
            fs::create_dir_all(&o).expect("key folder");
            chmod(&o, 0o700).expect("mode");
            schreiben(&o.join("schluessel"), t.as_bytes());
            let m = al["schluessel_modus"]
                .as_str()
                .map_or(0o600, |m| u32::from_str_radix(m, 8).expect("mode"));
            chmod(&o.join("schluessel"), m).expect("mode");
        }
        let fv = &al["firmenvorgabe"];
        if fv.is_object() {
            let mut werte = serde_json::Map::new();
            for (k, v) in fv.as_object().expect("object") {
                let v = match self.wert_pfad(v) {
                    Some(p) if v.as_str().is_some_and(|s| s.starts_with('@')) => {
                        json!(p.to_string_lossy())
                    }
                    _ => v.clone(),
                };
                werte.insert(k.clone(), v);
            }
            *self.env.einstellungen.borrow_mut() =
                sicherung::echt::einstellungen_lesen(Some(&Value::Object(werte)), "linux");
        }
        let jetzt = self.env.jetzt_ms();
        for e in al["betrieb"].as_array().into_iter().flatten() {
            let w = e["wurzel"].as_str().expect("wurzel");
            let p = self
                .ort(w, e["person"].as_str())
                .join(e["pfad"].as_str().expect("pfad"));
            if let Some(t) = e["text"].as_str() {
                schreiben(&p, t.as_bytes());
            } else if let Some(k) = e.get("kette").filter(|k| k.is_object()) {
                let q = k["quelle"].as_str().expect("quelle");
                fs::create_dir_all(p.parent().expect("parent")).expect("folder");
                for i in 0..k["zeilen"].as_u64().expect("zeilen") {
                    zeile(
                        p.parent().expect("parent"),
                        q,
                        jetzt + i,
                        &json!({"aktionsname": "vorgabe.geladen", "ergebnis": "geladen"}),
                    );
                }
            } else if let Some(s) = e.get("sqlite").filter(|s| s.is_object()) {
                datenbank(
                    &p,
                    s["tabelle"].as_str().expect("tabelle"),
                    s["zeilen"].as_u64().expect("zeilen"),
                );
            }
        }
        for e in al["ausserhalb"].as_array().into_iter().flatten() {
            let pfad = e["pfad"].as_str().expect("pfad");
            let p = match e["ort"].as_str() {
                Some("agenten") => self.env.p("agenten").join(pfad),
                Some(w) => self.ort(w, e["person"].as_str()).join(pfad),
                None => panic!("ort"),
            };
            schreiben(&p, e["text"].as_str().unwrap_or("").as_bytes());
        }
        if let Some(personen) = al["stelle"]["personen"].as_array() {
            let b = self.ort("system.stelle", None);
            schreiben(&b.join("stelle.json"), b"{\"fassung\":1}\n");
            let s = json!({"fassung": 1, "schluessel": [{"ab_ms": 1, "wert": format::hex(&self.stelle_schluessel)}]});
            let mut z = serde_json::Map::new();
            for (i, p) in personen.iter().enumerate() {
                let g = format::hex(&[u8::try_from(i + 1).expect("small"); 32]);
                self.personen
                    .insert(p.as_str().expect("id").to_owned(), g.clone());
                z.insert(
                    p.as_str().expect("id").to_owned(),
                    json!({"geheimnis": g, "seit_ms": 1, "texte": {}}),
                );
            }
            let kan = |v: &Value| format!("{}\n", formate::kette::kanonisch(v).expect("canonical"));
            schreiben(&b.join("personenbezug/schluessel.json"), kan(&s).as_bytes());
            schreiben(
                &b.join("personenbezug/zuordnung.json"),
                kan(&json!({"fassung": 1, "personen": z})).as_bytes(),
            );
            fs::create_dir_all(b.join("protokoll")).expect("folder");
            for i in 0..2 {
                zeile(
                    &b.join("protokoll"),
                    "stelle",
                    jetzt + i,
                    &json!({"aktionsname": "vorgabe.geladen", "ergebnis": "geladen"}),
                );
            }
        }
        if let Some(h) = al.get("kette_halbe_zeile").filter(|h| h.is_object()) {
            let p = self
                .ort("person.daten", None)
                .join(h["pfad"].as_str().expect("pfad"));
            let mut b = fs::read(&p).expect("chain");
            b.extend_from_slice(h["text"].as_str().expect("text").as_bytes());
            fs::write(&p, b).expect("write");
        }
        self.ausgang = stand(&self.env.p("betrieb"));
    }
}

fn zeile(ordner: &Path, quelle: &str, zeit: u64, v: &Value) {
    formate::kette::anhaengen_zeile(ordner, quelle, i64::try_from(zeit).expect("time"), v)
        .expect("line");
}

fn datenbank(p: &Path, tabelle: &str, zeilen: u64) {
    fs::create_dir_all(p.parent().expect("parent")).expect("folder");
    let db = rusqlite::Connection::open(p).expect("open");
    db.execute_batch(&format!(
        "CREATE TABLE {tabelle} (id INTEGER PRIMARY KEY, text TEXT NOT NULL);"
    ))
    .expect("table");
    for i in 0..zeilen {
        db.execute(
            &format!("INSERT INTO {tabelle} (text) VALUES (?1)"),
            [format!("Zeile {i}")],
        )
        .expect("row");
    }
}

/// The rows of the table `notizen` as one text.
fn zeilen_text(p: &Path) -> String {
    let db = rusqlite::Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .expect("open");
    let mut s = db
        .prepare("SELECT id, text FROM notizen ORDER BY id")
        .expect("query");
    let z: Vec<String> = s
        .query_map([], |r| {
            Ok(format!(
                "{}:{}",
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?
            ))
        })
        .expect("rows")
        .filter_map(Result::ok)
        .collect();
    format!("sqlite:{}", z.join("\n"))
}

fn zeilen_in(p: &Path, tabelle: &str) -> u64 {
    let db = rusqlite::Connection::open(p).expect("open");
    db.query_row(&format!("SELECT count(*) FROM {tabelle}"), [], |r| {
        r.get::<_, i64>(0)
    })
    .map(|n| u64::try_from(n).expect("count"))
    .expect("count")
}

fn code_von(stderr: &[String]) -> Option<String> {
    let z = stderr.last()?;
    let c = z.split(':').next()?.to_owned();
    (c != "sich.ok").then_some(c)
}

impl Lauf {
    fn schritt(&mut self, s: &Value) {
        if let Some(ms) = s["jetzt_ms"].as_u64() {
            self.env.jetzt.set(ms);
        }
        if let Some(n) = s["nonce"].as_str() {
            let mut a = [0u8; 24];
            a.copy_from_slice(&hex(n));
            *self.env.nonce.borrow_mut() = Some(a);
        }
        if s.get("befehl").is_some() && s.get("handlung").is_none() {
            self.befehl(s);
        } else if let Some(m) = s["manipulation"].as_str() {
            self.manipulation(m, s);
        } else if s["bibliothek"].as_str() == Some("wiederherstellen") {
            self.bibliothek(s);
        } else if let Some(h) = s["handlung"].as_str() {
            self.handlung(h, s);
        } else {
            panic!("{}: unknown step {s}", self.name);
        }
    }

    fn befehl(&mut self, s: &Value) {
        let args: Vec<String> = s["befehl"].as_array().expect("call")[1..]
            .iter()
            .map(|a| {
                let a = a.as_str().expect("arg");
                if a.starts_with('@') {
                    self.platz(a).to_string_lossy().into_owned()
                } else {
                    a.to_owned()
                }
            })
            .collect();
        let e = &s["erwartet"];
        let vorher = stand(&self.env.p("betrieb"));
        let ziele_vorher = stand(&self.env.p("ziel"));
        let pz_vorher = stand(&self.env.pruefziel_vorgabe());
        let pz_bestand = self.env.pruefziel_vorgabe().exists();
        let aus = ausfuehren(&args, &self.env);
        let n = &self.name;
        assert_eq!(
            u64::from(aus.rc),
            e["rc"].as_u64().expect("rc"),
            "{n}: {args:?} {:?}",
            aus.stderr
        );
        assert_eq!(
            code_von(&aus.stderr).as_deref(),
            e["code"].as_str(),
            "{n}: {args:?}"
        );
        for z in &aus.stderr {
            assert!(z.is_ascii(), "{n}: line not ASCII: {z}");
        }
        if e["stdout"].as_str() == Some("@neue_datei") {
            assert_eq!(aus.stdout.len(), 1, "{n}");
            let p = PathBuf::from(&aus.stdout[0]);
            assert!(p.is_file() && p.is_absolute(), "{n}");
            self.erzeugt.push(p);
            self.sicherungs_stand = stand(&self.env.p("betrieb"));
        }
        match e["betrieb"].as_str() {
            Some("unveraendert") => assert_eq!(
                stand(&self.env.p("betrieb")),
                vorher,
                "{n}: operation changed"
            ),
            Some("gleich_ausgangslage") => assert_eq!(
                stand(&self.env.p("betrieb")),
                self.ausgang,
                "{n}: not the start state"
            ),
            _ => {}
        }
        match e["pruefziel_danach"].as_str() {
            Some("fehlt") => assert!(
                !self.env.pruefziel_vorgabe().exists()
                    || pz_bestand && stand(&self.env.pruefziel_vorgabe()).is_empty(),
                "{n}: check target left"
            ),
            Some("unveraendert") => {
                assert_eq!(stand(&self.env.pruefziel_vorgabe()), pz_vorher, "{n}")
            }
            _ => {}
        }
        if e["ziel_danach"].as_str() == Some("unveraendert") {
            assert_eq!(
                stand(&self.env.p("ziel")),
                ziele_vorher,
                "{n}: target changed"
            );
        }
        if let Some(st) = e["stufen"].as_array() {
            let gruen: Vec<u64> = aus
                .stderr
                .iter()
                .filter_map(|z| {
                    z.strip_prefix("sich.stufe: ")?
                        .strip_suffix(" gruen")?
                        .parse()
                        .ok()
                })
                .collect();
            let soll: Vec<u64> = st.iter().filter_map(Value::as_u64).collect();
            assert_eq!(gruen, soll, "{n}: stages");
        }
        if let Some(z) = e["sqlite_zeilen"].as_u64() {
            assert_eq!(
                zeilen_in(
                    &self.ort("test.datenbank", None).join("index.sqlite"),
                    "notizen"
                ),
                z,
                "{n}"
            );
        }
        if let Some(p) = e["zuordnung_personen"].as_array() {
            let z: Value = serde_json::from_slice(
                &fs::read(
                    self.ort("system.stelle", None)
                        .join("personenbezug/zuordnung.json"),
                )
                .expect("zuordnung"),
            )
            .expect("json");
            let ist: Vec<&String> = z["personen"].as_object().expect("persons").keys().collect();
            let soll: Vec<&str> = p.iter().filter_map(Value::as_str).collect();
            assert_eq!(ist, soll, "{n}: persons");
        }
        if let Some(q) = e["quarantaene"].as_array() {
            let alle = stand(&self.env.quarantaene());
            for name in q.iter().filter_map(Value::as_str) {
                assert!(
                    alle.keys().any(|k| k.ends_with(name)),
                    "{n}: {name} not in the quarantine {alle:?}"
                );
            }
            assert!(
                alle.keys().any(|k| k.ends_with("GRUND.txt")),
                "{n}: GRUND.txt"
            );
            assert!(
                aus.stderr
                    .iter()
                    .any(|z| z.starts_with("sich.quarantaene: ")),
                "{n}"
            );
        }
        if let Some(k) = e["kette_gleich_sicherung"].as_str() {
            let r = format!("system.stelle/-/{k}");
            assert_eq!(
                stand(&self.env.p("betrieb")).get(&r),
                self.sicherungs_stand.get(&r),
                "{n}: chain"
            );
        }
        if let Some(k) = e["kette"].as_object() {
            for (pfad, zahl) in k {
                let b = fs::read(self.ort("person.daten", None).join(pfad)).expect("chain");
                assert_eq!(
                    b.iter().filter(|&&c| c == b'\n').count() as u64,
                    zahl.as_u64().expect("n"),
                    "{n}"
                );
            }
        }
        if e["kette_loeschmarke"].as_str() == Some("bleibt") {
            let b = fs::read(
                self.ort("system.stelle", None)
                    .join("protokoll/stelle-2026-12.jsonl"),
            )
            .expect("chain");
            assert!(
                String::from_utf8_lossy(&b).contains("person.geloescht"),
                "{n}"
            );
        }
        if let Some(g) = e["geloescht"].as_array() {
            let ist: Vec<String> = aus
                .stderr
                .iter()
                .filter_map(|z| z.strip_prefix("sich.geloescht: ").map(str::to_owned))
                .collect();
            let soll: Vec<String> = g
                .iter()
                .map(|x| self.name_von(x.as_str().expect("name")))
                .collect();
            assert_eq!(ist, soll, "{n}: deleted");
        }
        if let Some(b) = e["behalten"].as_array() {
            for x in b {
                let name = self.name_von(x.as_str().expect("name"));
                assert!(
                    self.env.p("ziel/lokal").join(&name).exists(),
                    "{n}: {name} gone"
                );
            }
        }
        if e["datei_danach"].as_str() == Some("fehlt") {
            assert!(
                !self.platz(s["befehl"][4].as_str().expect("path")).exists(),
                "{n}"
            );
        }
        if let Some(t) = e["inhalt"].as_str() {
            let p = self.platz(s["befehl"][4].as_str().expect("path"));
            assert_eq!(fs::read_to_string(&p).expect("read"), t, "{n}");
            assert_eq!(modus(&p), Some(0o600), "{n}");
        }
        if args.first().map(String::as_str) == Some("sicherung")
            && args.get(2).map(String::as_str) == Some("anlegen")
        {
            let k = self.env.schluessel_ordner().join("schluessel");
            if e["rc"].as_u64() == Some(0) {
                assert_eq!(modus(&k), Some(0o600), "{n}");
                assert_eq!(modus(&self.env.schluessel_ordner()), Some(0o700), "{n}");
                assert_eq!(fs::read(&k).expect("key").len(), 91, "{n}");
                self.sicherungs_stand.insert(
                    "schluessel".into(),
                    format::sha256_hex(&fs::read(&k).expect("key")),
                );
            } else if e["datei"].as_str() == Some("unveraendert") {
                assert_eq!(
                    Some(format::sha256_hex(&fs::read(&k).expect("key"))).as_ref(),
                    self.sicherungs_stand.get("schluessel"),
                    "{n}"
                );
            }
        }
        if e["manifest_groesse"].is_string() {
            let (m, _) = self.manifest();
            let eintrag = m["eintraege"]
                .as_array()
                .expect("entries")
                .iter()
                .find(|x| x["pfad"] == "protokoll/vorgabe-2026-12.jsonl")
                .expect("chain entry")
                .clone();
            let b = fs::read(
                self.ort("person.daten", None)
                    .join("protokoll/vorgabe-2026-12.jsonl"),
            )
            .expect("chain");
            let bis = b.iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
            assert_eq!(eintrag["groesse"].as_u64(), Some(bis as u64), "{n}");
        }
    }

    /// `@dateiN` is the name of the N-th backup this case made.
    fn name_von(&self, x: &str) -> String {
        if let Some(i) = x.strip_prefix("@datei") {
            let i: usize = i.parse().expect("number");
            return self.erzeugt[i - 1]
                .file_name()
                .expect("name")
                .to_string_lossy()
                .into_owned();
        }
        x.to_owned()
    }

    fn test_schluessel(&self) -> [u8; 32] {
        let t = fall(&self.name)["ausgangslage"]["schluessel"]
            .as_str()
            .map(str::to_owned)
            .expect("key of the case");
        gemeinsam::schluessel(&t)
    }

    /// Manifest and files of the last backup.
    fn manifest(&self) -> (Value, Vec<(Value, Vec<u8>)>) {
        let d = fs::read(self.platz("@letzte")).expect("backup");
        let (_, t) = format::oeffnen(&d, &self.test_schluessel()).expect("open");
        let n = u32::from_be_bytes([t[0], t[1], t[2], t[3]]) as usize;
        let m: Value = serde_json::from_slice(&t[4..4 + n]).expect("manifest");
        let mut pos = 4 + n;
        let mut aus = Vec::new();
        for e in m["eintraege"].as_array().expect("entries") {
            let g = e["groesse"].as_u64().unwrap_or(0) as usize;
            aus.push((e.clone(), t[pos..pos + g].to_vec()));
            pos += g;
        }
        (m, aus)
    }

    fn manipulation(&mut self, m: &str, s: &Value) {
        let pfad = self.platz(s["datei"].as_str().expect("file"));
        let mut d = fs::read(&pfad).expect("backup");
        match m {
            "byte_setzen" => {
                d[s["versatz"].as_u64().expect("offset") as usize] =
                    u8::try_from(s["wert"].as_u64().expect("value")).expect("byte");
            }
            "byte_aendern" => {
                d[s["versatz"].as_u64().expect("offset") as usize] ^=
                    u8::try_from(s["xor"].as_u64().expect("xor")).expect("byte");
                if s["pruefsumme_neu"].as_bool() == Some(true) {
                    let n = d.len() - 32;
                    let h = format::sha256(&d[..n]);
                    d[n..].copy_from_slice(&h);
                }
            }
            "neu_versiegeln" => d = self.neu_versiegeln(&d, s),
            _ => panic!("manipulation {m}"),
        }
        fs::write(&pfad, d).expect("write");
    }

    fn neu_versiegeln(&self, d: &[u8], s: &Value) -> Vec<u8> {
        let k = self.test_schluessel();
        let (kopf, _) = format::oeffnen(d, &k).expect("open");
        let (mut m, mut teile) = self.manifest();
        let ziel = |e: &Value| e["wurzel"] == s["wurzel"] && e["pfad"] == s["pfad"];
        match s["aenderung"].as_str().expect("change") {
            "datei_byte_aendern" => {
                let t = teile.iter_mut().find(|(e, _)| ziel(e)).expect("entry");
                t.1[0] ^= 1;
            }
            "sqlite_abschneiden" => {
                let t = teile.iter_mut().find(|(e, _)| ziel(e)).expect("entry");
                let seite = match u16::from_be_bytes([t.1[16], t.1[17]]) {
                    1 => 65_536,
                    n => usize::from(n),
                };
                let weg = s["seiten_weg"].as_u64().expect("pages") as usize * seite;
                let n = t.1.len().saturating_sub(weg).max(seite);
                t.1.truncate(n);
            }
            "kette_brechen" => {
                let t = teile.iter_mut().find(|(e, _)| ziel(e)).expect("entry");
                t.1 = kette_brechen(&t.1, s["zeile"].as_u64().expect("line") as usize);
            }
            "eintrag_hinzufuegen" => {
                let e = &s["eintrag"];
                let b = e["text"].as_str().expect("text").as_bytes().to_vec();
                let mut x = e.clone();
                x.as_object_mut().expect("object").remove("text");
                teile.push((x, b));
            }
            "manifest_entfernen" => {
                let mut t = vec![0u8; 4];
                for (_, b) in &teile {
                    t.extend_from_slice(b);
                }
                return format::versiegeln(
                    &t,
                    &k,
                    kopf.nonce,
                    kopf.erstellt_ms,
                    kopf.personenbezug,
                )
                .expect("seal");
            }
            a => panic!("change {a}"),
        }
        if s["manifest"].as_str() != Some("unveraendert") {
            for (e, b) in &mut teile {
                if e["art"] != "ordner" {
                    e["groesse"] = json!(b.len());
                    e["sha256"] = json!(format::sha256_hex(b));
                }
            }
            teile.sort_by(|a, b| {
                let key = |e: &Value| {
                    (
                        e["wurzel"].as_str().unwrap_or("").to_owned(),
                        e["person"].as_str().unwrap_or("").to_owned(),
                        e["pfad"].as_str().unwrap_or("").to_owned(),
                    )
                };
                key(&a.0).cmp(&key(&b.0))
            });
            m["eintraege"] = Value::Array(teile.iter().map(|(e, _)| e.clone()).collect());
        }
        let mb = formate::kette::kanonisch(&m)
            .expect("canonical")
            .into_bytes();
        let mut t = u32::try_from(mb.len()).expect("len").to_be_bytes().to_vec();
        t.extend_from_slice(&mb);
        for (_, b) in &teile {
            t.extend_from_slice(b);
        }
        format::versiegeln(&t, &k, kopf.nonce, kopf.erstellt_ms, kopf.personenbezug).expect("seal")
    }

    fn bibliothek(&mut self, s: &Value) {
        let n = self.name.clone();
        let vorher = stand(&self.env.p("betrieb"));
        let a = Auftrag {
            datei: self.platz(s["datei"].as_str().expect("file")),
            halt_nach_stufe: s["halt_nach_stufe"]
                .as_u64()
                .map(|h| u8::try_from(h).expect("stage")),
            ..Auftrag::default()
        };
        let mut bericht = Bericht::default();
        let r = wiederherstellen(&self.env, &a, &mut bericht).expect("stages green");
        assert!(r.angehalten, "{n}");
        assert_eq!(stand(&self.env.p("betrieb")), vorher, "{n}");
        // Modes after stage 7; owners and reading as the person need root and stand in the outside part.
        let rechte = &s["erwartet"]["rechte"]["linux"];
        for (k, v) in rechte.as_object().expect("rights") {
            let p = if k == "@pruefziel" {
                r.pruefziel.clone()
            } else {
                let (w, rest) = k.split_once('/').expect("path");
                r.pruefziel.join(w).join("-").join(rest)
            };
            let soll = u32::from_str_radix(v["modus"].as_str().expect("mode"), 8).expect("mode");
            assert_eq!(modus(&p), Some(soll), "{n}: {k}");
        }
        let _ = fs::remove_dir_all(&r.pruefziel);
    }

    fn handlung(&mut self, h: &str, s: &Value) {
        let n = self.name.clone();
        let jetzt = self.env.jetzt_ms();
        match h {
            "betrieb_aendern" => {
                let db = rusqlite::Connection::open(
                    self.ort("test.datenbank", None).join("index.sqlite"),
                )
                .expect("db");
                db.execute("DELETE FROM notizen WHERE id = 1", [])
                    .expect("delete");
                drop(db);
                schreiben(
                    &self
                        .ort("person.daten", None)
                        .join("gespraeche/s-0001/notiz.md"),
                    b"geaendert\n",
                );
            }
            "pruefziel_zaehlen" => {
                assert_eq!(
                    stand(&self.env.pruefziel_vorgabe()).len() as u64,
                    s["erwartet"]["dateien"].as_u64().expect("n"),
                    "{n}"
                );
            }
            "person_loeschen" => {
                let id = s["kennung"].as_str().expect("id");
                let g = hex(&self.personen[id]);
                let mut msg = b"wb-person-loeschung\n".to_vec();
                msg.extend_from_slice(&g);
                let marke = format::hex(&format::hmac_sha256(&self.stelle_schluessel, &msg));
                let b = self.ort("system.stelle", None);
                zeile(
                    &b.join("protokoll"),
                    "stelle",
                    jetzt + 10,
                    &json!({"aktionsname": "person.geloescht", "ergebnis": "geloescht", "handelnd": null, "loeschmarke": marke}),
                );
                let zp = b.join("personenbezug/zuordnung.json");
                let mut z: Value =
                    serde_json::from_slice(&fs::read(&zp).expect("zuordnung")).expect("json");
                z["personen"].as_object_mut().expect("persons").remove(id);
                schreiben(
                    &zp,
                    format!("{}\n", formate::kette::kanonisch(&z).expect("canonical")).as_bytes(),
                );
            }
            "kette_brechen_betrieb" => {
                let p = self
                    .ort(s["wurzel"].as_str().expect("row"), None)
                    .join(s["pfad"].as_str().expect("path"));
                let b = fs::read(&p).expect("chain");
                fs::write(
                    &p,
                    kette_brechen(&b, s["zeile"].as_u64().expect("line") as usize),
                )
                .expect("write");
            }
            "kette_anhaengen" => {
                let p = self
                    .ort("person.daten", None)
                    .join(s["pfad"].as_str().expect("path"));
                for i in 0..s["zeilen"].as_u64().expect("n") {
                    zeile(
                        p.parent().expect("parent"),
                        "vorgabe",
                        jetzt + 100 + i,
                        &json!({"aktionsname": "vorgabe.geladen", "ergebnis": "geladen"}),
                    );
                }
            }
            "kette_ersetzen" => {
                // A whole chain of its own that is no prefix of the one in the backup.
                let p = self
                    .ort("person.daten", None)
                    .join(s["pfad"].as_str().expect("path"));
                let o = p.parent().expect("parent").to_path_buf();
                let neu = self.env.p("neue-kette");
                let _ = fs::remove_dir_all(&neu);
                fs::create_dir_all(&neu).expect("folder");
                for i in 0..s["zeilen"].as_u64().expect("n") {
                    zeile(
                        &neu,
                        "vorgabe",
                        jetzt + 500 + i,
                        &json!({"aktionsname": "vorgabe.abgelehnt", "ergebnis": "abgelehnt"}),
                    );
                }
                for e in fs::read_dir(&o).expect("folder").filter_map(Result::ok) {
                    if e.file_name().to_string_lossy().starts_with("vorgabe") {
                        fs::remove_file(e.path()).expect("remove");
                    }
                }
                for e in fs::read_dir(&neu).expect("folder").filter_map(Result::ok) {
                    fs::copy(e.path(), o.join(e.file_name())).expect("copy");
                }
            }
            "datei_anlegen" => schreiben(
                &self.platz(s["pfad"].as_str().expect("path")),
                s["text"].as_str().expect("text").as_bytes(),
            ),
            "ziel_zaehlen" => {
                let z = self.platz(s["ziel"].as_str().expect("target"));
                let namen: BTreeSet<String> = fs::read_dir(&z)
                    .expect("target")
                    .filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect();
                let unsere = namen
                    .iter()
                    .filter(|x| {
                        self.erzeugt
                            .iter()
                            .any(|p| p.file_name().is_some_and(|f| f == x.as_str()))
                    })
                    .count();
                assert_eq!(
                    unsere as u64,
                    s["erwartet"]["sicherungen"].as_u64().expect("n"),
                    "{n}: {namen:?}"
                );
                for b in s["erwartet"]["behalten"].as_array().expect("kept") {
                    let name = self.name_von(b.as_str().expect("name"));
                    assert!(namen.contains(&name), "{n}: {name} gone");
                }
            }
            "suchen" => {
                let k = self.env.schluessel_ordner().join("schluessel");
                let roh = fs::read(&k)
                    .ok()
                    .and_then(|b| sicherung::schluessel::lesen(&b).ok());
                let mut muster: Vec<Vec<u8>> = Vec::new();
                for m in s["muster"]
                    .as_array()
                    .expect("patterns")
                    .iter()
                    .filter_map(Value::as_str)
                {
                    let g = self.geheimnis_g.clone().unwrap_or_default();
                    match m {
                        "G" => muster.push(g.into_bytes()),
                        "hex(G)" => muster.push(format::hex(g.as_bytes()).into_bytes()),
                        "base64(G)" => muster.push(b64_kodieren(g.as_bytes()).into_bytes()),
                        "schluessel_roh" => muster.extend(roh.map(|r| r.to_vec())),
                        "schluessel_hex" => {
                            muster.extend(roh.map(|r| format::hex(&r).into_bytes()))
                        }
                        "Name der Notiz notiz.md" => muster.push(b"notiz.md".to_vec()),
                        x => muster.push(x.as_bytes().to_vec()),
                    }
                }
                let o = self.platz(s["in"].as_str().expect("folder"));
                for e in fs::read_dir(&o).expect("folder").filter_map(Result::ok) {
                    let b = fs::read(e.path()).expect("read");
                    for m in &muster {
                        assert!(
                            m.is_empty() || !b.windows(m.len()).any(|w| w == m.as_slice()),
                            "{n}: {:?} found",
                            String::from_utf8_lossy(m)
                        );
                    }
                }
            }
            "schluessel_datei_schreiben" => {
                schreiben(
                    &self.platz(s["pfad"].as_str().expect("path")),
                    s["inhalt"].as_str().expect("text").as_bytes(),
                );
            }
            "schluessel_entfernen" => {
                fs::remove_file(self.env.schluessel_ordner().join("schluessel")).expect("remove")
            }
            "manifest_lesen" => {
                let (m, _) = self.manifest();
                for x in s["erwartet"]["nicht_enthalten"]
                    .as_array()
                    .expect("list")
                    .iter()
                    .filter_map(Value::as_str)
                {
                    for e in m["eintraege"].as_array().expect("entries") {
                        assert!(
                            !e["pfad"].as_str().unwrap_or("").ends_with(x),
                            "{n}: {x} in the manifest"
                        );
                    }
                }
            }
            "rechner_ersetzen" => {
                // A fresh machine: no operation, no key; the backup and the medium stay.
                let _ = fs::remove_dir_all(self.env.p("betrieb"));
                fs::create_dir_all(self.env.p("betrieb")).expect("folder");
                let _ = fs::remove_dir_all(self.env.schluessel_ordner());
            }
            "kette_pruefen" => {
                let o = self.ort("person.daten", None).join("protokoll");
                let p =
                    formate::kette::pruefe_quelle(&o, "vorgabe", formate::kette::NULL_HASH, None)
                        .expect("check");
                assert!(p.ok(), "{n}: chain after the restore");
                let soll: BTreeMap<String, String> = self
                    .sicherungs_stand_ohne_schluessel()
                    .into_iter()
                    .filter(|(k, _)| !k.contains("/sitzungen/"))
                    .collect();
                assert_eq!(stand(&self.env.p("betrieb")), soll, "{n}");
            }
            a if AUSSEN.contains(&a) => eprintln!("{n}: step {a} belongs to the outside test"),
            a => panic!("{n}: unknown step {a}"),
        }
    }

    fn sicherungs_stand_ohne_schluessel(&self) -> BTreeMap<String, String> {
        let mut s = self.sicherungs_stand.clone();
        s.remove("schluessel");
        s
    }
}

fn kette_brechen(b: &[u8], zeile: usize) -> Vec<u8> {
    let text = String::from_utf8(b.to_vec()).expect("utf8");
    let mut z: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
    let i = zeile.saturating_sub(1).min(z.len() - 1);
    let neu = z[i].replacen("\"ergebnis\":\"geladen\"", "\"ergebnis\":\"geladeX\"", 1);
    assert_ne!(neu, z[i], "the line to break holds no result geladen");
    z[i] = neu;
    z.concat().into_bytes()
}

fn b64_kodieren(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                s.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                s.push('=');
            }
        }
    }
    s
}

struct TestDienst {
    liste: bool,
}

impl Dienst for TestDienst {
    fn liste_ok(&self, _: &Path) -> bool {
        self.liste
    }
    fn anlegen(&self, pfad: &Path, bytes: &[u8]) -> Result<(), ()> {
        fs::write(pfad, bytes).map_err(|_| ())
    }
    fn abgleich(&self) -> Result<(), ()> {
        Ok(())
    }
}

fn rueckspiel_fall(name: &str, f: &Value) {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("rueckspiel-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&w);
    let dienst = f["dienst"].as_str().expect("service");
    let (ordner, eigener) = if dienst == "person" {
        (
            w.join("rueckspiel/person")
                .join(f["sid_ordner"].as_str().expect("sid")),
            w.join("rueckspiel/person")
                .join(f["sid_dienst"].as_str().expect("sid")),
        )
    } else {
        (
            w.join("rueckspiel").join(dienst),
            w.join("rueckspiel").join(dienst),
        )
    };
    fs::create_dir_all(&ordner).expect("folder");
    for (p, b) in f["dateien_b64"].as_object().expect("files") {
        schreiben(
            &ordner.join("dateien").join(p),
            &b64(b.as_str().expect("b64")),
        );
    }
    if let Some(m) = f["manifest"].as_str() {
        schreiben(&ordner.join("manifest.json"), m.as_bytes());
    }
    let ziel = w.join("dienst");
    fs::create_dir_all(&ziel).expect("folder");
    for (p, b) in f["vorher_im_dienst"].as_object().into_iter().flatten() {
        schreiben(&ziel.join(p), &b64(b.as_str().expect("b64")));
    }
    let vorher = stand(&ordner);
    let d = TestDienst {
        liste: f["liste"].as_str() == Some("richtig"),
    };
    let r = rueckspiel::uebernehmen(&eigener, dienst, &ziel, &d);
    let e = &f["erwartet"];
    assert_eq!(
        r.as_ref().err().map(|c| c.name()),
        e["code"].as_str(),
        "{name}"
    );
    let uebernommen: Vec<&str> = e["uebernommen"]
        .as_array()
        .expect("list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(
        r.as_ref()
            .map(|v| v.iter().map(String::as_str).collect::<Vec<_>>())
            .unwrap_or_default(),
        uebernommen,
        "{name}"
    );
    for p in &uebernommen {
        let soll = b64(f["dateien_b64"][*p].as_str().expect("b64"));
        assert_eq!(
            fs::read(ziel.join(p)).expect("taken over"),
            soll,
            "{name}: {p}"
        );
        assert!(!ziel.join(format!("{p}.neu")).exists(), "{name}: .neu left");
    }
    match e["ordner_danach"].as_str() {
        Some("leer") => assert!(stand(&ordner).is_empty(), "{name}: folder not empty"),
        Some("unveraendert") => assert_eq!(stand(&ordner), vorher, "{name}"),
        x => panic!("{name}: {x:?}"),
    }
    let _ = fs::remove_dir_all(&w);
}

#[test]
fn alle_faelle_laufen() {
    let mut gelaufen = 0;
    let mut aussen = Vec::new();
    for name in alle_faelle() {
        if matches!(name.as_str(), "format-bekannt" | "kopf-stufen") {
            continue; // tests/format.rs
        }
        let f = fall(&name);
        eprintln!("case {name}");
        if name.starts_with("rueckspiel-") {
            rueckspiel_fall(&name, &f);
            gelaufen += 1;
            continue;
        }
        if f["ebene"] == "aussentest" {
            aussen.push(name.clone());
        }
        let mut l = Lauf::neu(&name, &f["ausgangslage"]);
        if f["ausgangslage"]["schreiber"].is_object() {
            // A writer runs while the backup copies the database (section 8).
            let p = l.ort("test.datenbank", None).join("index.sqlite");
            let halt = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let h2 = halt.clone();
            let p2 = p.clone();
            let t = std::thread::spawn(move || {
                let db = rusqlite::Connection::open(p2).expect("open");
                let mut i = 0u64;
                while !h2.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = db.execute(
                        "INSERT INTO notizen (text) VALUES (?1)",
                        [format!("neu {i}")],
                    );
                    i += 1;
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            });
            for s in f["schritte"].as_array().expect("steps") {
                l.schritt(s);
            }
            halt.store(true, std::sync::atomic::Ordering::Relaxed);
            t.join().expect("writer");
        } else {
            for s in f["schritte"].as_array().expect("steps") {
                l.schritt(s);
            }
        }
        let _ = fs::remove_dir_all(&l.env.wurzel);
        gelaufen += 1;
    }
    assert_eq!(
        aussen,
        [
            "a151-agentenlauf-erreicht-nichts",
            "a151-keine-cloud",
            "a19-sichern-frischer-rechner"
        ]
    );
    assert!(gelaufen >= 49, "{gelaufen}");
}

#[test]
fn kein_netz_im_crate() {
    // Decision 3 and case a151-keine-cloud: no network in the source and no network crate in the manifest.
    let quelle = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for e in fs::read_dir(quelle.join("src"))
        .expect("src")
        .filter_map(Result::ok)
    {
        let t = fs::read_to_string(e.path()).expect("source");
        for m in [
            "TcpStream",
            "UdpSocket",
            "TcpListener",
            "std::net",
            "ToSocketAddrs",
        ] {
            assert!(!t.contains(m), "{m} in {:?}", e.path());
        }
    }
    let toml = fs::read_to_string(quelle.join("Cargo.toml")).expect("manifest");
    for m in ["reqwest", "hyper", "ureq", "tokio", "curl", "rustls"] {
        assert!(!toml.contains(&format!("\n{m} ")), "{m}");
    }
    let _ = Aufbewahrung::Anzahl(1);
}

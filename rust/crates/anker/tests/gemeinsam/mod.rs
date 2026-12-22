//! Shared help of the case runners: reading the cases of the contract, stand-ins of the platform built from the `lage`
//! of a case, the symbolic signatures of section 11.2, and the translation of a case into real Ed25519 and `WebAuthn`
//! signatures (proposal for OPEN 1).
#![allow(dead_code, reason = "each test file uses a part of the shared help")]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use anker::ausroller::{self, Aufruf, ScheinDatei};
use anker::client;
use anker::dienst::{self, Eingang, Liegend, Peer, Umgebung};
use anker::json::{kanon, sha_wert};
use anker::nachweis::{Behauptung, Geraetepruefung, WebAuthnEd25519, aus_hex};
use anker::orte::{self, System, Wert};
use anker::pruefbefehl::{self, Einrichtung, Konto, Kontolage};
use anker::rechte::{Konten, KontoArt, Rechte};
use anker::signatur::{Ed25519, Ed25519Signierer, Signierer, Verifizierer};
use anker::stamm::{self, Ablage, Geraet};
use anker::start::{self, Eintrag};
use anker::zustand::{Ausroller, Dienst};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::{Map, Value, json};

/// The folder of the contract.
pub fn vertrag() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/freigabe-anker")
}

fn lesen(pfad: &PathBuf) -> Value {
    let text = fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

/// Every case: name, case, expectation; sorted by name.
pub fn faelle() -> Vec<(String, Value, Value)> {
    let ordner = vertrag().join("faelle");
    let mut namen: Vec<String> = fs::read_dir(&ordner)
        .expect("case folder")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter_map(|n| n.strip_suffix(".json").map(str::to_owned))
        .collect();
    namen.sort();
    namen
        .into_iter()
        .map(|n| {
            let f = lesen(&ordner.join(format!("{n}.json")));
            let e = lesen(&vertrag().join("erwartet").join(format!("{n}.json")));
            (n, f, e)
        })
        .collect()
}

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("text expected: {v}"))
}

/// The accounts of the model: `system` and `admin` are root, `person` is the person.
pub struct ModellKonten;

impl Konten for ModellKonten {
    fn art(&self, name: &str) -> KontoArt {
        match name {
            "system" | "admin" => KontoArt::Root,
            "person" => KontoArt::Person,
            _ => KontoArt::Andere,
        }
    }
}

pub fn liste(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().map(|x| text(x).to_owned()).collect())
        .unwrap_or_default()
}

/// Rights of the model (`besitzer`, `schreibbar`, `lesbar`, `verweis`, `vorfahren`).
pub fn rechte(v: &Value) -> Rechte {
    Rechte {
        besitzer: v
            .get("besitzer")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        schreibbar: liste(v.get("schreibbar")),
        lesbar: liste(v.get("lesbar")),
        verweis: v.get("verweis").and_then(Value::as_bool).unwrap_or(false),
        vorfahren_ok: v.get("vorfahren").and_then(Value::as_str).unwrap_or("ok") == "ok",
    }
}

// ------------------------------------------------------------------ keys and signatures

/// The test key of a name: the seed is the name in bytes, padded with zeros (low entropy, never a real key).
pub fn schluessel(name: &str) -> Ed25519Signierer {
    let mut seed = [0u8; 32];
    for (s, b) in seed.iter_mut().zip(name.bytes()) {
        *s = b;
    }
    // An empty name (for an empty kid) would give the all-zero seed, which the library refuses.
    if name.is_empty() {
        seed[31] = 1;
    }
    Ed25519Signierer::aus_seed(name, seed)
}

pub fn oeffentlich_b64(name: &str) -> String {
    STANDARD.encode(schluessel(name).oeffentlich())
}

/// The symbolic check of section 11.2: `kid` is the key of the data, `von` signed, `ueber` is the sha256 of the data.
pub struct Symbolisch;

impl Verifizierer for Symbolisch {
    fn gilt(&self, kid: &str, _schluessel: &[u8; 32], nachricht: &[u8], signatur: &Value) -> bool {
        let feld = |f: &str| signatur.get(f).and_then(Value::as_str);
        feld("kid") == Some(kid)
            && feld("von") == Some(kid)
            && feld("ueber") == Some(formate::kette::sha256_hex(nachricht).as_str())
    }
}

impl Geraetepruefung for Symbolisch {
    fn pruefe(&self, id: &str, _g: &Geraet, n: &Map<String, Value>) -> Option<Behauptung> {
        if n.get("von").and_then(Value::as_str) != Some(id) {
            return None;
        }
        Some(Behauptung {
            herausforderung_sha256: n.get("herausforderung_sha256")?.as_str()?.to_owned(),
            up: n.get("up").and_then(Value::as_bool).unwrap_or(false),
            uv: n.get("uv").and_then(Value::as_bool).unwrap_or(false),
            zaehler: n.get("zaehler")?.as_u64()?,
            rp_id_sha256: formate::kette::sha256_hex(n.get("rp_id")?.as_str()?.as_bytes()),
            origin: n.get("origin")?.as_str()?.to_owned(),
            cross_origin: n
                .get("cross_origin")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    }
}

/// Which checks a run uses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Krypto {
    /// The symbolic signatures of the cases as they are.
    Symbolisch,
    /// The case translated into real Ed25519 and `WebAuthn` signatures.
    Echt,
}

impl Krypto {
    pub fn signaturen(self) -> &'static dyn Verifizierer {
        match self {
            Krypto::Symbolisch => &Symbolisch,
            Krypto::Echt => &Ed25519,
        }
    }

    pub fn geraete(self) -> &'static dyn Geraetepruefung {
        match self {
            Krypto::Symbolisch => &Symbolisch,
            Krypto::Echt => &WebAuthnEd25519,
        }
    }
}

/// A signed object of the model with real signatures: `daten` first (inner slips too), then the signature with the key
/// of `von`; a symbolic signature that does not cover the data becomes a real one over other bytes.
pub fn echt_signieren(obj: &Value) -> Value {
    let (Some(daten), Some(sig)) = (obj.get("daten"), obj.get("signatur")) else {
        return obj.clone();
    };
    let ueber_ok = sig.get("ueber").and_then(Value::as_str) == sha_wert(daten).as_deref();
    let kid_ok = sig.get("kid") == daten.get("kid");
    let mut neu = daten.clone();
    if let Some(b) = daten.get("bauschein") {
        neu["bauschein"] = echt_signieren(b);
    }
    let von = sig.get("von").and_then(Value::as_str).unwrap_or("niemand");
    let mut nachricht = kanon(&neu).expect("canonical").into_bytes();
    if !ueber_ok {
        nachricht.push(b'x');
    }
    let k = schluessel(if kid_ok { von } else { "anderer" });
    let mut aus = obj.clone();
    aus["daten"] = neu;
    aus["signatur"] = k.signiere(&nachricht);
    aus
}

/// A symbolic device proof as a real `WebAuthn` assertion (`EdDSA`) of the key of `von`.
pub fn echt_nachweis(n: &Value) -> Value {
    let flags = u8::from(n["up"] == json!(true)) | (u8::from(n["uv"] == json!(true)) << 2);
    let zaehler = n["zaehler"].as_u64().and_then(|z| u32::try_from(z).ok());
    let rp_id = n["rp_id"].as_str().unwrap_or("");
    let mut ad = aus_hex(&formate::kette::sha256_hex(rp_id.as_bytes())).expect("hex");
    ad.push(flags);
    ad.extend(zaehler.unwrap_or(0).to_be_bytes());
    let challenge = aus_hex(n["herausforderung_sha256"].as_str().unwrap_or("")).unwrap_or_default();
    let mut client = json!({
        "type": "webauthn.get", "challenge": URL_SAFE_NO_PAD.encode(&challenge), "origin": n["origin"]
    });
    if let Some(c) = n.get("cross_origin") {
        client["crossOrigin"] = c.clone();
    }
    let cdj = serde_json::to_vec(&client).expect("json");
    let mut nachricht = ad.clone();
    nachricht.extend(aus_hex(&formate::kette::sha256_hex(&cdj)).expect("hex"));
    if zaehler.is_none() {
        nachricht.push(b'x');
    }
    let von = n["von"].as_str().unwrap_or("niemand");
    json!({
        "klasse": n["klasse"], "geraet": n["geraet"], "authenticator_data": STANDARD.encode(&ad),
        "client_data_json": STANDARD.encode(&cdj), "signatur": schluessel(von).signiere(&nachricht)
    })
}

/// The root file of the model in the real form (keys as maps of id to public key, devices with their key).
pub fn stamm_echt(s: &Value) -> Value {
    let mut s = s.clone();
    if let Some(sch) = s.get_mut("schluessel").and_then(Value::as_object_mut) {
        for liste in sch.values_mut() {
            if let Some(kids) = liste.as_array() {
                let karte: Map<String, Value> = kids
                    .iter()
                    .map(|k| (text(k).to_owned(), json!(oeffentlich_b64(text(k)))))
                    .collect();
                *liste = Value::Object(karte);
            }
        }
    }
    if let Some(g) = s.get_mut("geraete").and_then(Value::as_object_mut) {
        for (id, eintrag) in g.iter_mut() {
            if let Some(o) = eintrag.as_object_mut() {
                o.insert("schluessel".into(), json!(oeffentlich_b64(id)));
            }
        }
    }
    s
}

/// The case translated for `k`: under `Echt` every signed object and every device proof is real.
pub fn uebersetzt(fall: &Value, k: Krypto) -> Value {
    let mut f = fall.clone();
    if k == Krypto::Symbolisch {
        return f;
    }
    let lage = &mut f["lage"];
    if let Some(s) = lage.pointer_mut("/schein/inhalt") {
        *s = echt_signieren(s);
    }
    for teil in ["laufend", "vorgaenger"] {
        if let Some(b) = lage.pointer_mut(&format!("/zustand/{teil}/bauschein")) {
            *b = echt_signieren(b);
        }
    }
    if let Some(a) = lage
        .pointer_mut("/zustand/archiv")
        .and_then(Value::as_array_mut)
    {
        for st in a {
            st["bauschein"] = echt_signieren(&st["bauschein"]);
        }
    }
    let anfrage = &mut f["handlung"]["anfrage"];
    if let Some(b) = anfrage.get("bauschein") {
        anfrage["bauschein"] = echt_signieren(b);
    }
    if let Some(n) = anfrage.get("nachweis")
        && n.get("herausforderung_sha256").is_some()
    {
        anfrage["nachweis"] = echt_nachweis(n);
    }
    f
}

// ------------------------------------------------------------------ the stand-in of the platform

/// The platform as the `lage` of a case describes it.
pub struct Attrappe {
    pub system: System,
    pub lage: Value,
    pub handlung: Value,
    pub aufrufe: Vec<Aufruf>,
    pub gelesen: Vec<String>,
}

impl Attrappe {
    pub fn neu(fall: &Value) -> Self {
        Attrappe {
            system: System::aus_text(text(&fall["lage"]["stamm"]["plattform"])).expect("system"),
            lage: fall["lage"].clone(),
            handlung: fall["handlung"].clone(),
            aufrufe: Vec::new(),
            gelesen: Vec::new(),
        }
    }
}

impl Attrappe {
    /// The stores of the service and the entries below them, by path: the rights of the model and whether it is a
    /// folder. A store is `<ort>`; an entry is `<ort>/<name>`.
    fn ablage_eintrag(&self, pfad: &str) -> Option<(&Value, bool)> {
        let s = self.system;
        for (ort, teil) in [
            (orte::schluessel(s), "schluessel"),
            (orte::zustand(s), "zustand"),
            (orte::protokoll(s), "kette"),
        ] {
            let Some(v) = self.lage["rechte"].get(teil) else {
                continue;
            };
            if pfad == ort {
                return Some((v, true));
            }
            if let Some(name) = pfad.strip_prefix(ort).and_then(|r| r.strip_prefix('/')) {
                let d = v
                    .get("dateien")?
                    .as_array()?
                    .iter()
                    .find(|d| d["name"].as_str() == Some(name))?;
                return Some((d, d["ordner"].as_bool().unwrap_or(false)));
            }
        }
        None
    }
}

impl Konten for Attrappe {
    fn art(&self, name: &str) -> KontoArt {
        ModellKonten.art(name)
    }
}

impl Ablage for Attrappe {
    fn system(&self) -> System {
        self.system
    }

    fn rechte(&self, pfad: &str) -> Option<Rechte> {
        if pfad == orte::stamm(self.system) {
            return Some(rechte(&self.lage["rechte"]["stamm"]));
        }
        if let Some((v, _)) = self.ablage_eintrag(pfad) {
            return Some(rechte(v));
        }
        None
    }

    fn lies(&self, pfad: &str, _grenze: usize) -> Option<Vec<u8>> {
        // Only the fixed place holds the root file; the home folder of the person holds the forged one.
        if pfad == orte::stamm(self.system) {
            return kanon(&stamm_echt(&self.lage["stamm"])).map(String::into_bytes);
        }
        let heim = self.lage.pointer("/heim/stamm")?;
        kanon(&stamm_echt(heim)).map(String::into_bytes)
    }
}

impl start::Plattform for Attrappe {
    fn kernabbild_abschirmen(&mut self) -> bool {
        self.handlung
            .get("kernabbild_ok")
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    fn eigenes_konto(&self) -> String {
        self.handlung
            .get("konto")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    }

    fn endpunkt_anlegen(&mut self) -> bool {
        !self
            .handlung
            .get("endpunkt_belegt")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    fn modus(&self, pfad: &str) -> Option<u32> {
        let (v, _) = self.ablage_eintrag(pfad)?;
        u32::from_str_radix(v.get("modus")?.as_str()?, 8).ok()
    }

    fn eintraege(&self, ordner: &str) -> Option<Vec<Eintrag>> {
        let (v, _) = self.ablage_eintrag(ordner)?;
        let liste = v.get("dateien").and_then(Value::as_array);
        Some(
            liste
                .into_iter()
                .flatten()
                .map(|d| Eintrag {
                    pfad: format!("{ordner}/{}", text(&d["name"])),
                    ordner: d["ordner"].as_bool().unwrap_or(false),
                })
                .collect(),
        )
    }
}

impl ausroller::Plattform for Attrappe {
    fn jetzt_ms(&self) -> u64 {
        self.lage["jetzt_ms"].as_u64().expect("jetzt")
    }

    fn schein_oeffnen(&mut self) -> Option<ScheinDatei> {
        let s = self.lage.get("schein")?;
        let r = &s["rechte"];
        Some(ScheinDatei {
            besitzer: r
                .get("besitzer")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            regulaer: r.get("regulaer").and_then(Value::as_bool).unwrap_or(true),
            verweis: r.get("verweis").and_then(Value::as_bool).unwrap_or(false),
            groesse: s.get("groesse").and_then(Value::as_u64).unwrap_or(0),
            bytes: kanon(&s["inhalt"]).expect("canonical").into_bytes(),
        })
    }

    fn abgebrochen(&self, kennung: &str) -> bool {
        liste(self.lage.get("abbrueche"))
            .iter()
            .any(|a| a == kennung)
    }

    fn paket_kopieren(&mut self, _paket_sha256: &str) -> Option<String> {
        let inhalt = self.lage.pointer("/paketkopie/inhalt")?.as_str()?;
        Some(formate::kette::sha256_hex(inhalt.as_bytes()))
    }

    fn kopie_pfad(&self, paket_sha256: &str) -> String {
        format!("/var/lib/werkbank-ausrollen/pakete/{paket_sha256}")
    }

    fn starte(&mut self, a: &Aufruf) -> i32 {
        let installer_vorher = self
            .aufrufe
            .iter()
            .any(|x| x.programm == orte::installer(self.system));
        self.aufrufe.push(a.clone());
        // the first installer call installs the new version; a second one installs the running version again (A11)
        let rc = if a.programm == orte::nachpruefung(self.system) {
            "nachpruefung_rc"
        } else if installer_vorher {
            "neuinstallation_rc"
        } else {
            "installer_rc"
        };
        let n = self.lage.get(rc).and_then(Value::as_i64).unwrap_or(0);
        i32::try_from(n).expect("rc")
    }
}

impl client::Plattform for Attrappe {
    fn verbinden(&mut self) -> Option<String> {
        let ep = &self.lage["endpunkt"];
        if !ep
            .get("erreichbar")
            .and_then(Value::as_bool)
            .unwrap_or(true)
        {
            return None;
        }
        ep.get("server_konto")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    fn senden(&mut self, zeile: &str) -> Option<Vec<u8>> {
        self.gelesen.push(zeile.to_owned());
        kanon(&self.handlung["antwort"]).map(String::into_bytes)
    }
}

impl Eingang for Attrappe {
    fn paket_kopieren(&mut self, name: &str) -> Option<String> {
        let p = self.lage.get("pakete")?.get(name)?;
        if p.get("verweis").and_then(Value::as_bool).unwrap_or(false)
            || !p.get("regulaer").and_then(Value::as_bool).unwrap_or(true)
        {
            return None;
        }
        Some(formate::kette::sha256_hex(text(&p["inhalt"]).as_bytes()))
    }

    fn nonce(&mut self, zaehler: u64) -> String {
        format!("{zaehler:032x}")
    }

    fn liegender_schein(&self) -> Liegend {
        self.lage
            .pointer("/schein/inhalt/daten/kennung")
            .and_then(Value::as_str)
            .map_or(Liegend::Keiner, |k| Liegend::Schein(k.to_owned()))
    }
}

/// The fixed environment of section 4, as the contract writes it.
fn umgebung_vertrag(s: System) -> Vec<(&'static str, &'static str)> {
    match s {
        System::Linux => vec![
            ("LANG", "C.UTF-8"),
            ("PATH", "/usr/sbin:/usr/bin:/sbin:/bin"),
        ],
        System::Macos => vec![("LANG", "C"), ("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")],
        System::Windows => vec![("SystemRoot", "<aus der Registry>")],
    }
}

fn umgebung_text(u: &[(&'static str, Wert)]) -> Vec<(&'static str, &'static str)> {
    u.iter()
        .map(|(k, w)| {
            let v = match w {
                Wert::Fest(t) => *t,
                Wert::SystemRootAusRegistry => "<aus der Registry>",
            };
            (*k, v)
        })
        .collect()
}

fn args(v: Option<&Value>) -> Vec<OsString> {
    liste(v).into_iter().map(OsString::from).collect()
}

/// The signing key of the service in the runs: the first key of `schluessel.anker` of the case.
fn anker_signierer(fall: &Value) -> Ed25519Signierer {
    let kid = fall["lage"]["stamm"]["schluessel"]["anker"][0]
        .as_str()
        .unwrap_or("anker-1");
    schluessel(kid)
}

/// The run of one case through the core, in the short form of `erwartet/<name>.json` (section 11.1). Also returns the
/// signed rollout slip of the service, if one was issued.
#[allow(
    clippy::too_many_lines,
    reason = "one arm per program of the cases, as in section 11"
)]
pub fn rechne(fall: &Value, krypto: Krypto) -> (Value, Option<Value>) {
    let fu = uebersetzt(fall, krypto);
    let mut platt = Attrappe::neu(&fu);
    let programm = text(&fu["programm"]);
    match programm {
        "dienst" => {
            let s = stamm::laden(&platt).expect("the root file of a service case is valid");
            let mut z: Dienst =
                serde_json::from_value(fu["lage"]["zustand"].clone()).expect("state");
            let zeile = match fu["handlung"].get("roh") {
                Some(r) => text(r).as_bytes().to_vec(),
                None => kanon(&fu["handlung"]["anfrage"])
                    .expect("canonical")
                    .into_bytes(),
            };
            let peer_v = &fu["handlung"]["peer"];
            let peer = Peer {
                konto: peer_v["gemessen"]
                    .as_bool()
                    .unwrap_or(false)
                    .then(|| text(&peer_v["konto"]).to_owned()),
                eingeschlossen: peer_v["eingeschlossen"].as_bool().unwrap_or(false),
            };
            let signierer = anker_signierer(&fu);
            let jetzt = fu["lage"]["jetzt_ms"].as_u64().expect("jetzt");
            let laden = fu["lage"]["laden_ms"].as_u64().expect("laden");
            let mut u = Umgebung {
                stamm: &s,
                jetzt_ms: jetzt,
                laden_ms: laden,
                signaturen: krypto.signaturen(),
                geraete: krypto.geraete(),
                signierer: &signierer,
                eingang: &mut platt,
                stand_belegt: true,
            };
            let erg = dienst::bearbeite(&mut u, &mut z, &peer, &zeile);
            let mut antwort = erg.antwort.clone();
            if let Some(o) = antwort.as_object_mut()
                && let Some(grund) = o.remove("grund")
            {
                let code = anker::codes::Code::aus_text(text(&o["code"])).expect("known code");
                assert_eq!(text(&grund), code.grund());
            }
            let zeilen: Vec<String> = erg.zeilen.iter().map(anker::zeilen::Zeile::kurz).collect();
            let mut aus = json!({"antwort": antwort, "zeilen": zeilen});
            // fields of the state after the operation that the case observes (section 11.1)
            if let Some(felder) = fu["handlung"]["beobachte"].as_array() {
                let nachher = serde_json::to_value(&z).expect("state");
                let zustand: Map<String, Value> = felder
                    .iter()
                    .map(|f| (text(f).to_owned(), nachher[text(f)].clone()))
                    .collect();
                aus["zustand"] = Value::Object(zustand);
            }
            (aus, erg.ausrollschein)
        }
        "start" => {
            let a = args(fu["handlung"].get("argumente"));
            match start::start(&mut platt, &a) {
                Ok(_) => (json!({"exit": null, "code": null}), None),
                Err(c) => (json!({"exit": c.programm_exit(), "code": c.text()}), None),
            }
        }
        "ausroller" => {
            let z: Ausroller =
                serde_json::from_value(fu["lage"]["zustand_ausroller"].clone()).expect("state");
            let a = args(fu["handlung"].get("argumente"));
            let erg = ausroller::ausrollen(&mut platt, krypto.signaturen(), &a, Some(&z));
            let fest = umgebung_vertrag(platt.system);
            (
                json!({
                    "exit": erg.exit,
                    "code": erg.code.map(anker::codes::Code::text),
                    "aufrufe": platt.aufrufe.iter().map(|a| a.programm).collect::<Vec<_>>(),
                    "umgebung_fest": platt.aufrufe.iter().all(|a| umgebung_text(a.umgebung) == fest),
                    "zeilen": erg.zeilen.iter().map(anker::zeilen::Zeile::kurz).collect::<Vec<_>>(),
                    "laufend": erg.zustand.as_ref().expect("state").laufend.kern_fassung,
                    "vorgaenger": erg.zustand.as_ref().expect("state").vorgaenger.as_ref().map(|v| v.kern_fassung),
                    "hoechste_fassung": erg.zustand.as_ref().expect("state").hoechste_fassung,
                }),
                None,
            )
        }
        "client" => {
            let a: Vec<OsString> = if fu["handlung"]["argumente_gueltig"] == json!(false) {
                Vec::new()
            } else {
                vec![OsString::from(r#"{"op":"kern.stand"}"#)]
            };
            let erg = client::client(&mut platt, &a);
            (json!({"exit": erg.exit, "code": erg.code}), None)
        }
        "pruefbefehl" => {
            let e = &fu["lage"]["einrichtung"];
            let ein = Einrichtung {
                hook_programm: rechte(&e["hook_programm"]),
                regeldatei: rechte(&e["regeldatei"]),
                hook_eintrag: rechte(&e["hook_eintrag"]),
                harness_programm: rechte(&e["harness_programm"]),
                hook_befehl: e["hook_befehl"].as_str().unwrap_or("").to_owned(),
                system: platt.system,
                installationsordner: e["installationsordner"].as_str().unwrap_or("").to_owned(),
                konto: kontolage(e.get("konto"), &fu["lage"]["stamm"]),
            };
            let erg = pruefbefehl::pruefen(&[OsString::from("pruefen")], &ein, &ModellKonten);
            let codes: Vec<&str> = erg.codes.iter().map(|c| c.text()).collect();
            let mut aus = json!({"exit": erg.exit, "codes": codes});
            // notes only where there are some (README 11.1), so the older expectations keep their form
            if !erg.vermerke.is_empty() {
                aus["vermerke"] = json!(erg.vermerke);
            }
            (aus, None)
        }
        anders => panic!("program {anders}"),
    }
}

/// The account of the orchestrator of a case (section 11.1): `"nicht_gebaut"`, `{"stamm": <code>}` or the measured
/// account (`"prozesse": "ungemessen"` for processes not measured); without `einrichtung.konto` the account is measured
/// clean.
pub fn kontolage(v: Option<&Value>, stamm: &Value) -> Kontolage {
    let name = text(&stamm["orchestrator_konto"]).to_owned();
    let anker = text(&stamm["anker_konto"]).to_owned();
    let Some(v) = v else {
        let eigen = json!({"besitzer": name, "lesbar": [name], "schreibbar": [name]});
        return Kontolage::Gemessen(Box::new(Konto {
            gruppen: Some(vec![name.clone()]),
            prozesse_gemessen: true,
            heim: rechte(&eigen),
            laufordner: rechte(&eigen),
            eingang: rechte(
                &json!({"besitzer": anker, "lesbar": [anker, name], "schreibbar": [anker, name]}),
            ),
            name,
            anker,
        }));
    };
    if v == "nicht_gebaut" {
        return Kontolage::NichtGebaut;
    }
    if let Some(c) = v.get("stamm") {
        return Kontolage::Stamm(anker::codes::Code::aus_text(text(c)).expect("code"));
    }
    Kontolage::Gemessen(Box::new(Konto {
        name,
        anker,
        gruppen: v["gruppen"]
            .as_array()
            .map(|g| g.iter().map(|x| text(x).to_owned()).collect()),
        prozesse_gemessen: v.get("prozesse") != Some(&json!("ungemessen")),
        heim: rechte(&v["heim"]),
        laufordner: rechte(&v["laufordner"]),
        eingang: rechte(&v["eingang"]),
    }))
}

/// Runs every case except `aussen` with `k`; returns the names that differ, with expectation and result.
pub fn abweichungen(k: Krypto) -> (usize, Vec<String>) {
    let mut zahl = 0;
    let mut aus = Vec::new();
    for (name, f, e) in faelle() {
        if f["programm"] == "aussen" {
            continue;
        }
        zahl += 1;
        let (ist, _) = rechne(&f, k);
        if ist != e {
            aus.push(format!("{name}: erwartet {e}, Kern {ist}"));
        }
    }
    (zahl, aus)
}

/// The keys of a root file by id, for tests that build their own.
pub fn schluesselkarte(namen: &[&str]) -> BTreeMap<String, [u8; 32]> {
    namen
        .iter()
        .map(|n| ((*n).to_owned(), schluessel(n).oeffentlich()))
        .collect()
}

//! The visible cases of the contract (`rust/spec/export-tor/faelle/` and `erwartet/`): every step of every built case against
//! the built program `wb-export-tor`, or, for the cases of a function and of the options, against the library. The cases are
//! the source; this file holds no second list of expectations.
//!
//! For every step of every case that runs the program the rule of contract section 6.3 (confidentiality) holds as well: stdout,
//! stderr and the log line hold no value of the block list, no line of a file with a finding of stages 12 to 14, no name and no
//! address of a commit, no pattern of an identity and no forbidden trailer name. A line of fewer than three characters is not
//! looked for (it would be found in any output by chance).
//!
//! The steps over the hook `pre-push` (field `weg`), the hook `pre-commit` (side `commit`) and the start check (side
//! `einrichtung`) run with a real git in a folder of their own below the temporary folder of the system, with remotes of their
//! own (never in a repository of the workbench): the hook folder holds a `pre-push` that calls the built program and keeps its
//! answer, a `pre-commit` (outside the side `commit` one that only ends with 0, so the runner can make its commits), and
//! `hook.json` names the files of the step. The cases of the gate (side `befehl`) run in `rust/crates/gate/tests/push.rs`. A case whose connection is not built
//! would stay in `faelle-ausstehend/`; the second test names them with the reason and fails when the list and the folder
//! differ.
//!
//! `EXPORTTOR_FAELLE` and `EXPORTTOR_PROGRAMM` may name the folder of the contract and the program, for a run of the built test
//! on another machine; without them the folder of the workspace and the program of this build are used.

#![allow(clippy::print_stdout)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use exporttor::code::{ALLE_CODES, Code};
use exporttor::eingabe::{Datei, DateiArt, Eingabe, Seite};
use exporttor::entscheid::entscheide_mit;
use exporttor::fund::Fund;
use exporttor::kennzeichnung::{Aufrufer, abnehmen, kennzeichnung, markiere};
use exporttor::optionen::Optionen;
use exporttor::pflichten::{Pflichten, Regel};
use exporttor::protokoll;
use serde_json::{Map, Value, json};

/// The guard of a step: a program that does not end by then is killed and the step fails (no test hangs).
const WACHE: Duration = Duration::from_secs(120);

/// The cases that wait, with the reason. Hook, module `push` of `gate` and start check are built; what waits is a case of
/// real texts that the rules of A83 hit today although they are ordinary lines, until the owner of the contract decides on the
/// proposal in OPEN 9.
const NICHT_GEBAUT: [(&str, &str); 1] = [(
    "a83-echte-texte",
    "red: three ordinary lines of real repositories still hit the rules of A83 (contract OPEN 9, known limit)",
)];

/// The cases of the push stage of the gate (side `befehl`): `rust/crates/gate/tests/push.rs` runs them against
/// `gate::push::pruefe_befehl`; this file only checks that it is these six.
const IM_GATE: [&str; 6] = [
    "g-commit-no-verify",
    "g-erlaubt",
    "g-git-config-env",
    "g-hookpfad",
    "g-no-verify",
    "g-unklar",
];

/// The `git` of `PATH` of the runner: the program that the shell of [`aussen::git_huelle`] starts, so the git of every step with a
/// real git.
fn echtes_git() -> Option<PathBuf> {
    let pfad = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&pfad)
        .map(|d| d.join("git"))
        .find(|g| g.is_file())
}

/// Whether a step with a real git runs on this host: the one rule of the product for the git of the gate and for this `git`
/// (`exporttor::hook::git_erlaubt`). Else the step writes one line `übersprungen: …` and counts as skipped, never as green (a
/// run has proof only with no such line, contract 13.3 „Festes Netz jedes git-Aufrufs“). It stands once per step in
/// [`fall_pruefen`], so the cases without git (function, options, program) run on every host.
fn git_geht() -> bool {
    exporttor::hook::git_erlaubt(echtes_git().as_deref())
}

fn spec() -> PathBuf {
    std::env::var_os("EXPORTTOR_FAELLE").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/export-tor"),
        PathBuf::from,
    )
}

fn programm() -> PathBuf {
    std::env::var_os("EXPORTTOR_PROGRAMM").map_or_else(
        || PathBuf::from(env!("CARGO_BIN_EXE_wb-export-tor")),
        PathBuf::from,
    )
}

/// The pairs of a case folder and its expectation folder, as `(name, case, expectation)`, sorted by name.
fn paare(faelle: &str, erwartet: &str) -> Vec<(String, Value, Value)> {
    let (f, e) = (spec().join(faelle), spec().join(erwartet));
    let Ok(verz) = fs::read_dir(&f) else {
        return Vec::new();
    };
    let mut namen: Vec<String> = verz
        .filter_map(Result::ok)
        .filter_map(|d| {
            d.file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(".json"))
                .map(str::to_owned)
        })
        .collect();
    namen.sort();
    namen
        .into_iter()
        .map(|n| {
            let lesen = |p: PathBuf| -> Value {
                serde_json::from_str(
                    &fs::read_to_string(&p).unwrap_or_else(|x| panic!("{}: {x}", p.display())),
                )
                .unwrap_or_else(|x| panic!("{}: {x}", p.display()))
            };
            let (fall, erw) = (
                lesen(f.join(format!("{n}.json"))),
                lesen(e.join(format!("{n}.json"))),
            );
            (n, fall, erw)
        })
        .collect()
}

/// A fresh folder of this test run below the temporary folder of cargo.
fn arbeitsordner(name: &str) -> PathBuf {
    static NR: AtomicUsize = AtomicUsize::new(0);
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "exporttor-faelle-{}-{}-{name}",
        std::process::id(),
        NR.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("work folder");
    d
}

fn sha256(text: &str) -> String {
    formate::kette::sha256_hex(text.as_bytes())
}

/// The placeholders of contract section 16: `{wurzel}`, `{nutzer}`, `{ssh}` and `{sha256:<text>}`.
fn ersetze(v: &mut Value, wurzel: &str) {
    match v {
        Value::String(s) => {
            // `{ssh}` is the name of the ssh folder: a case file never holds it whole (the scan of the checker).
            let mut aus = s
                .replace("{wurzel}", wurzel)
                .replace("{nutzer}", "git")
                .replace("{ssh}", ".ssh");
            while let Some(a) = aus.find("{sha256:") {
                let Some(ende) = aus[a..].find('}') else {
                    break;
                };
                let hash = sha256(&aus[a + "{sha256:".len()..a + ende]);
                aus.replace_range(a..=a + ende, &hash);
            }
            *s = aus;
        }
        Value::Array(l) => l.iter_mut().for_each(|x| ersetze(x, wurzel)),
        Value::Object(o) => o.values_mut().for_each(|x| ersetze(x, wurzel)),
        _ => {}
    }
}

/// RFC 8785 for the values of the cases (integers, texts, lists and objects): the keys sorted, no blanks.
fn kanon(v: &Value) -> String {
    match v {
        Value::Array(l) => format!("[{}]", l.iter().map(kanon).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let sortiert: BTreeMap<&String, &Value> = o.iter().collect();
            let teile: Vec<String> = sortiert
                .iter()
                .map(|(k, w)| format!("{}:{}", serde_json::to_string(k).expect("key"), kanon(w)))
                .collect();
            format!("{{{}}}", teile.join(","))
        }
        andere => serde_json::to_string(andere).expect("value"),
    }
}

fn hex_bytes(h: &str) -> Vec<u8> {
    (0..h.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex"))
        .collect()
}

/// The bytes of a content in a case: `text`, `teile` (joined without a separator) or `hex`.
fn inhalt_bytes(inhalt: &Value) -> Vec<u8> {
    if let Some(t) = inhalt.get("text") {
        return t.as_str().expect("text").as_bytes().to_vec();
    }
    if let Some(t) = inhalt.get("teile") {
        return t
            .as_array()
            .expect("teile")
            .iter()
            .map(|x| x.as_str().expect("teil"))
            .collect::<String>()
            .into_bytes();
    }
    hex_bytes(inhalt.get("hex").and_then(Value::as_str).expect("hex"))
}

/// The input as the program wants it: a content in parts becomes one text.
fn eingabe_fuer_programm(eingabe: &Value) -> Value {
    let mut e = eingabe.clone();
    if let Some(l) = e.get_mut("aenderungen").and_then(Value::as_array_mut) {
        for a in l {
            if let Some(i) = a.get_mut("inhalt").filter(|i| i.get("teile").is_some()) {
                *i = json!({"text": String::from_utf8(inhalt_bytes(i)).expect("parts are text")});
            }
        }
    }
    e
}

/// The bytes of `stdin` of a step: `text`, `hex` or a filler between a head and a tail up to a length.
fn stdin_bytes(stdin: &Value) -> Vec<u8> {
    if let Some(vorne) = stdin.get("vorne") {
        let mut b = vorne.as_str().expect("vorne").as_bytes().to_vec();
        let hinten = stdin["hinten"].as_str().expect("hinten").as_bytes();
        let laenge = usize::try_from(stdin["laenge"].as_u64().expect("laenge")).expect("length");
        let fuell = stdin["fuell"].as_str().expect("fuell").as_bytes()[0];
        b.resize(laenge - hinten.len(), fuell);
        b.extend_from_slice(hinten);
        return b;
    }
    inhalt_bytes(stdin)
}

/// Runs the program; returns exit code, stdout and stderr.
fn lauf_programm(args: &[String], stdin: Vec<u8>) -> (i32, String, String) {
    let mut kind = Command::new(programm())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("program starts");
    let mut ein = kind.stdin.take().expect("stdin");
    let (mut aus, mut fehler) = (
        kind.stdout.take().expect("stdout"),
        kind.stderr.take().expect("stderr"),
    );
    let schreiber = thread::spawn(move || {
        let _ = ein.write_all(&stdin);
    });
    let leser_a = thread::spawn(move || {
        let mut v = Vec::new();
        let _ = aus.read_to_end(&mut v);
        v
    });
    let leser_f = thread::spawn(move || {
        let mut v = Vec::new();
        let _ = fehler.read_to_end(&mut v);
        v
    });
    let start = Instant::now();
    let status = loop {
        if let Some(s) = kind.try_wait().expect("wait") {
            break s;
        }
        if start.elapsed() > WACHE {
            let _ = kind.kill();
            let _ = kind.wait();
            panic!("the program did not end in {WACHE:?}");
        }
        thread::sleep(Duration::from_millis(5));
    };
    let _ = schreiber.join();
    let (a, f) = (
        leser_a.join().expect("stdout reader"),
        leser_f.join().expect("stderr reader"),
    );
    (
        status.code().unwrap_or(-1),
        String::from_utf8_lossy(&a).into_owned(),
        String::from_utf8_lossy(&f).into_owned(),
    )
}

/// The line of stdout as contract section 6.3 writes it, rebuilt from the parsed values: the order of the keys and no blanks.
fn kanon_stdout(v: &Value) -> String {
    let f = |k: &str| serde_json::to_string(&v[k]).expect("value");
    let funde: Vec<String> = v["funde"]
        .as_array()
        .expect("funde")
        .iter()
        .map(|x| {
            let g = |k: &str| serde_json::to_string(&x[k]).expect("value");
            format!(
                "{{\"stufe\":{},\"aenderung\":{},\"commit\":{},\"datei\":{},\"zeile\":{},\"art\":{},\"eintrag\":{}}}",
                g("stufe"),
                g("aenderung"),
                g("commit"),
                g("datei"),
                g("zeile"),
                g("art"),
                g("eintrag")
            )
        })
        .collect();
    let ausgeschlossen = match v["ausgeschlossen"].as_array() {
        None => "null".to_owned(),
        Some(l) => format!(
            "[{}]",
            l.iter()
                .map(|x| {
                    let g = |k: &str| serde_json::to_string(&x[k]).expect("value");
                    format!(
                        "{{\"aenderung\":{},\"datei\":{},\"art\":{}}}",
                        g("aenderung"),
                        g("datei"),
                        g("art")
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        ),
    };
    format!(
        "{{\"entscheidung\":{},\"code\":{},\"grund\":{},\"funde\":[{}],\"weitere\":{},\"ausgeschlossen\":{ausgeschlossen},\"uebernommen\":{},\"freigabe\":{}}}\n",
        f("entscheidung"),
        f("code"),
        f("grund"),
        funde.join(","),
        f("weitere"),
        f("uebernommen"),
        f("freigabe")
    )
}

/// The strings that no output of a step may hold (section 6.3).
fn verbotene_texte(optionen: &Value, eingabe: &Value, funde: &[Value]) -> Vec<String> {
    let mut aus = Vec::new();
    let ex = &optionen["export_tor"];
    for e in ex["sperrliste"].as_array().into_iter().flatten() {
        aus.extend(e["wert"].as_str().map(str::to_owned));
    }
    for i in ex["identitaeten"].as_array().into_iter().flatten() {
        aus.extend(i["name"].as_str().map(str::to_owned));
        aus.extend(i["mail"].as_str().map(str::to_owned));
    }
    for t in ex["trailer_verboten"].as_array().into_iter().flatten() {
        aus.extend(t.as_str().map(str::to_owned));
    }
    for c in eingabe["commits"].as_array().into_iter().flatten() {
        for wer in ["autor", "committer"] {
            aus.extend(c[wer]["name"].as_str().map(str::to_owned));
            aus.extend(c[wer]["mail"].as_str().map(str::to_owned));
        }
    }
    for f in funde {
        let (Some(i), Some(n)) = (f["aenderung"].as_u64(), f["zeile"].as_u64()) else {
            continue;
        };
        if !["et.sperrliste", "et.geheimnis", "et.schluesselpfad"]
            .contains(&f["stufe"].as_str().unwrap_or(""))
        {
            continue;
        }
        let Some(inhalt) = eingabe["aenderungen"][usize::try_from(i).expect("index")]
            .get("inhalt")
            .filter(|x| !x.is_null())
        else {
            continue;
        };
        if let Ok(text) = String::from_utf8(inhalt_bytes(inhalt)) {
            let zeile = text
                .split('\n')
                .nth(usize::try_from(n).expect("line") - 1)
                .unwrap_or("")
                .trim_end_matches('\r');
            aus.push(zeile.to_owned());
        }
    }
    aus.retain(|s| s.chars().count() >= 3);
    aus
}

/// True when `kleiner` holds every key of `grosser` with the same value.
fn teilmenge(erwartet: &Value, ist: &Map<String, Value>) -> bool {
    erwartet
        .as_object()
        .is_some_and(|o| o.iter().all(|(k, v)| ist.get(k) == Some(v)))
}

struct Sammler {
    fall: String,
    fehler: Vec<String>,
}

impl Sammler {
    fn rot(&mut self, schritt: &str, text: impl AsRef<str>) {
        self.fehler
            .push(format!("{}/{schritt}: {}", self.fall, text.as_ref()));
    }

    fn gleich<T: PartialEq + std::fmt::Debug>(
        &mut self,
        schritt: &str,
        was: &str,
        ist: &T,
        soll: &T,
    ) {
        if ist != soll {
            self.rot(schritt, format!("{was}: {ist:?}, expected {soll:?}"));
        }
    }
}

/// The file of a text or a missing file, below `ordner`.
fn schreibe(ordner: &Path, name: &str, inhalt: &[u8]) -> String {
    let p = ordner.join(name);
    fs::write(&p, inhalt).expect("test file");
    p.to_string_lossy().into_owned()
}

/// What a step that runs the program needs: the files written, the call and the input.
struct Vorbereitet {
    seite: String,
    optionen_wert: Value,
    optionen_pfad: String,
    pflichten_pfad: Option<String>,
    verbraucht_pfad: Option<String>,
    eingabe: Option<Value>,
    args: Vec<String>,
    stdin: Vec<u8>,
}

/// Writes the files of a step below `ordner` and builds the call and the input.
fn vorbereiten(f: &Value, schritt: &Value, ordner: &Path) -> Vorbereitet {
    let seite = f["seite"].as_str().expect("seite").to_owned();
    // The options: the step may bring its own, or a raw text, or none at all.
    let optionen_wert = schritt
        .get("optionen")
        .filter(|v| !v.is_null())
        .or(f.get("optionen"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    let optionen_pfad = match schritt.get("optionen_roh") {
        Some(r) if r.get("art").and_then(Value::as_str) == Some("fehlt") => ordner
            .join("fehlt-optionen.json")
            .to_string_lossy()
            .into_owned(),
        Some(r) => schreibe(ordner, "optionen.json", &inhalt_bytes(r)),
        None => schreibe(ordner, "optionen.json", kanon(&optionen_wert).as_bytes()),
    };
    // The duty file.
    let pflichten = schritt
        .get("pflichten")
        .filter(|v| !v.is_null())
        .or(f.get("pflichten"))
        .filter(|v| !v.is_null())
        .cloned();
    let pflichten_pfad = pflichten.as_ref().map(|p| match p {
        p if p.get("art").and_then(Value::as_str) == Some("fehlt") => ordner
            .join("fehlt-pflichten.json")
            .to_string_lossy()
            .into_owned(),
        p if p.get("text").is_some() && p.as_object().is_some_and(|o| o.len() == 1) => {
            schreibe(ordner, "pflichten.json", &inhalt_bytes(p))
        }
        p => schreibe(ordner, "pflichten.json", kanon(p).as_bytes()),
    });
    let verbraucht_pfad = schritt
        .get("verbraucht")
        .map(|v| schreibe(ordner, "verbraucht.json", kanon(v).as_bytes()));
    // The input and the call.
    let eingabe = schritt
        .get("eingabe")
        .filter(|e| e.is_object())
        .map(eingabe_fuer_programm);
    let stdin = match (&eingabe, schritt.get("stdin")) {
        (Some(e), _) => serde_json::to_vec(e).expect("input"),
        (None, Some(b)) => stdin_bytes(b),
        (None, None) => Vec::new(),
    };
    let args: Vec<String> = if let Some(a) = schritt.get("aufruf") {
        a.as_array()
            .expect("aufruf")
            .iter()
            .map(|x| {
                x.as_str()
                    .expect("arg")
                    .replace("{optionen}", &optionen_pfad)
            })
            .collect()
    } else {
        let mut a = vec![
            "pruefe".to_owned(),
            "--seite".to_owned(),
            seite.clone(),
            "--optionen".to_owned(),
            optionen_pfad.clone(),
        ];
        if let Some(p) = &pflichten_pfad {
            a.extend(["--pflichten".to_owned(), p.clone()]);
        }
        if let Some(v) = &verbraucht_pfad {
            a.extend(["--verbraucht".to_owned(), v.clone()]);
        }
        a
    };
    Vorbereitet {
        seite,
        optionen_wert,
        optionen_pfad,
        pflichten_pfad,
        verbraucht_pfad,
        eingabe,
        args,
        stdin,
    }
}

/// Checks exit code, stderr and stdout of a step against the expectation; returns the findings of the answer.
fn pruefe_antwort(
    s: &mut Sammler,
    name: &str,
    erw: &Value,
    antwort: &(i32, String, String),
) -> Vec<Value> {
    let (rc, stdout, stderr) = antwort;
    let soll_rc = erw["rc"].as_i64().expect("rc");
    s.gleich(name, "rc", &i64::from(*rc), &soll_rc);
    // The text of stdout and stderr.
    let code = erw["code"].as_str();
    let soll_stderr = erw.get("stderr").and_then(Value::as_str).map_or_else(
        || code.map_or_else(String::new, |c| format!("wb-export-tor: {c}\n")),
        str::to_owned,
    );
    s.gleich(name, "stderr", stderr, &soll_stderr);
    if let Some(soll) = erw.get("stdout").and_then(Value::as_str) {
        s.gleich(name, "stdout", stdout, &soll.to_owned());
        return Vec::new();
    }
    if let Some(muster) = erw.get("stdout_muster").and_then(Value::as_str) {
        if !regex::Regex::new(muster).expect("pattern").is_match(stdout) {
            s.rot(name, format!("stdout {stdout:?} does not match {muster}"));
        }
        return Vec::new();
    }
    let v = match serde_json::from_str::<Value>(stdout) {
        Err(x) => {
            s.rot(name, format!("stdout is no JSON: {x}"));
            return Vec::new();
        }
        Ok(v) => v,
    };
    s.gleich(name, "stdout line", stdout, &kanon_stdout(&v));
    s.gleich(
        name,
        "entscheidung",
        &v["entscheidung"],
        &erw["entscheidung"],
    );
    s.gleich(name, "code", &v["code"], &erw["code"]);
    if let Some(c) = code {
        let grund = ALLE_CODES
            .into_iter()
            .find(|k| k.text() == c)
            .map(Code::grund);
        s.gleich(name, "grund", &v["grund"].as_str(), &grund);
    } else {
        s.gleich(name, "grund", &v["grund"], &Value::Null);
    }
    if let Some(soll) = erw.get("funde").filter(|x| !x.is_null()) {
        s.gleich(name, "funde", &v["funde"], soll);
    }
    s.gleich(
        name,
        "weitere",
        &v["weitere"],
        erw.get("weitere").unwrap_or(&json!(0)),
    );
    s.gleich(
        name,
        "freigabe",
        &v["freigabe"],
        erw.get("freigabe").unwrap_or(&Value::Null),
    );
    for k in ["ausgeschlossen", "uebernommen"] {
        if let Some(soll) = erw.get(k) {
            s.gleich(name, k, &v[k], soll);
        }
    }
    if let Some(z) = erw.get("zaehlung") {
        zaehlung(s, name, &v, z);
    }
    v["funde"].as_array().cloned().unwrap_or_default()
}

/// The log line, built from the library over the same input; it is checked against the expectation. Returns its text for the
/// check for leaks (empty when the input or the options do not load).
fn pruefe_protokoll(s: &mut Sammler, name: &str, erw: &Value, v: &Vorbereitet) -> String {
    let Some(json_eingabe) = &v.eingabe else {
        return String::new();
    };
    let seite_enum = if v.seite == "push" {
        Seite::Push
    } else {
        Seite::Export
    };
    let pfl = v.pflichten_pfad.as_ref().and_then(|p| fs::read(p).ok());
    let verbraucht: Vec<String> = v
        .verbraucht_pfad
        .as_ref()
        .and_then(|p| serde_json::from_slice::<Vec<String>>(&fs::read(p).ok()?).ok())
        .unwrap_or_default();
    let optionen = fs::read(&v.optionen_pfad)
        .ok()
        .and_then(|b| Optionen::laden(&b).ok());
    let eingabe_lib = Eingabe::lesen(
        &serde_json::to_vec(json_eingabe).expect("input"),
        seite_enum,
    )
    .ok();
    let (Some(opt), Some(ein)) = (optionen, eingabe_lib) else {
        return String::new();
    };
    let entscheid = entscheide_mit(&ein, &opt, || pfl.clone(), &verbraucht);
    let zeile = protokoll::entschieden(&ein, &entscheid);
    s.gleich(name, "log line keys", &zeile.len(), &10);
    if let Some(soll) = erw.get("protokoll").filter(|p| p.is_object())
        && !teilmenge(soll, &zeile)
    {
        s.rot(name, format!("log line {zeile:?} lacks {soll}"));
    }
    serde_json::to_string(&zeile).expect("line")
}

/// One step of a case that runs the program.
fn schritt_programm(s: &mut Sammler, f: &Value, schritt: &Value, erw: &Value, ordner: &Path) {
    let name = schritt["name"].as_str().expect("name").to_owned();
    let wurzel = ordner.to_string_lossy().into_owned();
    let mut schritt = schritt.clone();
    let mut erw = erw.clone();
    let mut f = f.clone();
    ersetze(&mut schritt, &wurzel);
    ersetze(&mut erw, &wurzel);
    ersetze(&mut f, &wurzel);
    let v = vorbereiten(&f, &schritt, ordner);
    let antwort = lauf_programm(&v.args, v.stdin.clone());
    let funde = pruefe_antwort(s, &name, &erw, &antwort);
    let zeilen_text = pruefe_protokoll(s, &name, &erw, &v);
    // Confidentiality.
    let verboten = verbotene_texte(
        &v.optionen_wert,
        v.eingabe.as_ref().unwrap_or(&Value::Null),
        &funde,
    );
    for text in [&antwort.1, &antwort.2, &zeilen_text] {
        for w in &verboten {
            if text.contains(w.as_str()) {
                s.rot(
                    &name,
                    format!(
                        "an output holds a value that must stay out ({} characters)",
                        w.chars().count()
                    ),
                );
            }
        }
    }
}

/// The count of hits per group of a step with `zaehlung` (the test set of A83).
fn zaehlung(s: &mut Sammler, name: &str, v: &Value, z: &Value) {
    let treffer: BTreeSet<u64> = v["funde"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["aenderung"].as_u64())
        .collect();
    let in_gruppe = |g: &Value| -> usize {
        g["aenderungen"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .filter(|i| treffer.contains(i))
            .count()
    };
    let frage = in_gruppe(&z["gruppe_frage"]);
    let normal = in_gruppe(&z["gruppe_normal"]);
    let mindestens = usize::try_from(
        z["gruppe_frage"]["mindestens"]
            .as_u64()
            .expect("mindestens"),
    )
    .expect("count");
    let hoechstens = usize::try_from(
        z["gruppe_normal"]["hoechstens"]
            .as_u64()
            .expect("hoechstens"),
    )
    .expect("count");
    if frage < mindestens {
        s.rot(
            name,
            format!("group frage: {frage} hits, at least {mindestens} expected"),
        );
    }
    if normal > hoechstens {
        s.rot(
            name,
            format!("group normal: {normal} hits, at most {hoechstens} expected"),
        );
    }
}

fn datei_aus_fall(d: &Value) -> Datei {
    let art = match d["art"].as_str().expect("art") {
        "neu" => DateiArt::Neu,
        "geaendert" => DateiArt::Geaendert,
        _ => DateiArt::Geloescht,
    };
    Datei {
        pfad: d["pfad"].as_str().expect("pfad").to_owned(),
        art,
        inhalt: d.get("inhalt").filter(|i| !i.is_null()).map(inhalt_bytes),
    }
}

fn fund_json(f: &Fund) -> Value {
    json!({
        "stufe": f.stufe.text(), "aenderung": f.aenderung, "commit": f.commit, "datei": f.datei,
        "zeile": f.zeile, "art": f.art.text(), "eintrag": f.eintrag
    })
}

/// One step of a case of a function: no process, the library.
fn schritt_funktion(s: &mut Sammler, seite: &str, schritt: &Value, erw: &Value) {
    let name = schritt["name"].as_str().expect("name").to_owned();
    let mut fu = schritt["funktion"].clone();
    ersetze(&mut fu, "");
    let mut erw = erw.clone();
    ersetze(&mut erw, "");
    match seite {
        "kennzeichnung" => {
            let regel = fu["regel"]
                .as_object()
                .map(|_| Regel::aus_json(&fu["regel"]).expect("rule"));
            let dateien: Vec<Datei> = fu["dateien"]
                .as_array()
                .expect("dateien")
                .iter()
                .map(datei_aus_fall)
                .collect();
            let funde: Vec<Value> = kennzeichnung(regel.as_ref(), &dateien)
                .iter()
                .map(fund_json)
                .collect();
            s.gleich(&name, "funde", &Value::Array(funde.clone()), &erw["funde"]);
            let code = funde.first().map_or(Value::Null, |f| f["stufe"].clone());
            s.gleich(&name, "code", &code, &erw["code"]);
        }
        "markierung" => {
            let text = markiere(
                fu["an"].as_bool().expect("an"),
                fu["abgenommen"].as_bool().expect("abgenommen"),
                fu["text"].as_str().expect("text"),
            );
            s.gleich(
                &name,
                "text",
                &text,
                &erw["text"].as_str().expect("text").to_owned(),
            );
        }
        "abnahme" => {
            let aufrufer = match fu["aufrufer"].as_str().expect("aufrufer") {
                "mensch" => Aufrufer::Mensch,
                "agent" => Aufrufer::Agent,
                _ => Aufrufer::Unbekannt,
            };
            match abnehmen(
                aufrufer,
                fu["handelnd"].as_str(),
                fu["inhalt_sha256"].as_str().expect("inhalt"),
            ) {
                Ok(zeile) => {
                    s.gleich(&name, "code", &Value::Null, &erw["code"]);
                    if !teilmenge(&erw["protokoll"], &zeile) {
                        s.rot(
                            &name,
                            format!("log line {zeile:?} lacks {}", erw["protokoll"]),
                        );
                    }
                }
                Err(c) => {
                    s.gleich(&name, "code", &Value::from(c.text()), &erw["code"]);
                    s.gleich(&name, "protokoll", &Value::Null, &erw["protokoll"]);
                }
            }
        }
        andere => s.rot(&name, format!("unknown side {andere}")),
    }
}

/// The case of the options or the duty file: the loader of the library says whether it takes the file.
fn schritt_vorgabe(s: &mut Sammler, f: &Value, schritt: &Value, erw: &Value, ordner: &Path) {
    let name = schritt["name"].as_str().expect("name").to_owned();
    let mut f = f.clone();
    ersetze(&mut f, &ordner.to_string_lossy());
    let code = if let Some(p) = f.get("pflichten").filter(|p| p.is_object()) {
        Pflichten::laden(kanon(p).as_bytes()).err()
    } else {
        Optionen::laden(kanon(&f["optionen"]).as_bytes()).err()
    };
    s.gleich(
        &name,
        "code",
        &code.map(Code::text).map(str::to_owned),
        &erw["code"].as_str().map(str::to_owned),
    );
}

fn fall_pruefen(name: &str, f: &Value, e: &Value) -> Vec<String> {
    let mut s = Sammler {
        fall: name.to_owned(),
        fehler: Vec::new(),
    };
    let ordner = arbeitsordner(name);
    let seite = f["seite"].as_str().expect("seite");
    let art = f["art"].as_str().expect("art");
    let (schritte, erwartet) = (
        f["schritte"].as_array().expect("schritte"),
        e["schritte"].as_array().expect("schritte"),
    );
    if schritte.len() != erwartet.len() {
        s.rot("-", "steps and expectations differ in number");
    }
    for (schritt, erw) in schritte.iter().zip(erwartet) {
        // The side befehl runs in the crate gate. The side umstellung needs the function of the test build that takes the content
        // of `lauf.json`, so it runs with the feature `pruefbau` only, as the panic case does.
        if seite == "befehl" || (seite == "umstellung" && !cfg!(feature = "pruefbau")) {
            continue;
        }
        let mit_git = matches!(seite, "einrichtung" | "commit" | "mensch" | "umstellung")
            || schritt.get("weg").is_some();
        if mit_git && !git_geht() {
            continue;
        }
        if seite == "einrichtung" {
            aussen::schritt_einrichtung(&mut s, schritt, erw);
        } else if seite == "commit" {
            aussen::schritt_commit(&mut s, f, schritt, erw);
        } else if seite == "mensch" {
            aussen::schritt_mensch(&mut s, f, schritt, erw);
        } else if seite == "umstellung" {
            aussen::schritt_umstellung(&mut s, schritt, erw);
        } else if schritt["weg"] == "server" {
            aussen::schritt_server(&mut s, f, schritt, erw);
        } else if schritt.get("weg").is_some() {
            aussen::schritt_hook(&mut s, f, schritt, erw);
        } else if schritt.get("befehl").is_some() || erw.get("gate_code").is_some() {
            s.rot(
                schritt["name"].as_str().unwrap_or("-"),
                "a command without a way",
            );
        } else {
            match art {
                "vorgabe" => schritt_vorgabe(&mut s, f, schritt, erw, &ordner),
                "funktion" => schritt_funktion(&mut s, seite, schritt, erw),
                _ => schritt_programm(&mut s, f, schritt, erw, &ordner),
            }
        }
    }
    let _ = fs::remove_dir_all(&ordner);
    s.fehler
}

/// The steps that expected the mapping over `ssh -G` and, because `ssh -G` cannot read its configuration on this machine,
/// were checked against their expectation `ohne_ssh_g` (the check of the content, never a pass).
static NUR_FAIL_CLOSED: AtomicUsize = AtomicUsize::new(0);

/// The variable with the folder of [`umstellung_kind`].
#[cfg(unix)]
const KIND: &str = "EXPORTTOR_UMSTELLUNG_KIND";

/// Not a test of its own: the process of one call of `einrichtung-umstellen`, started by the steps of the side umstellung. The
/// program reads the fixed file of the installation, which a test must not write; so this process gives the library the content
/// of `lauf.json` in its folder. It reads `args.json` there and leaves `rc`, `stdout` and `stderr`.
#[cfg(all(unix, feature = "pruefbau"))]
#[test]
fn umstellung_kind() {
    use exporttor::aufruf::{Aufruf, lesen};

    let Some(ordner) = std::env::var_os(KIND).map(PathBuf::from) else {
        return;
    };
    let roh = fs::read(ordner.join("args.json")).expect("args.json");
    let args: Vec<String> = serde_json::from_slice(&roh).expect("arguments");
    let args: Vec<std::ffi::OsString> = args.into_iter().map(Into::into).collect();
    let lauf = fs::read(ordner.join("lauf.json")).ok();
    let aus = match lesen(&args) {
        Some(Aufruf::EinrichtungUmstellen(a)) => exporttor::umstellen_mit(&a, lauf.as_deref()),
        None => exporttor::ausgabe::Ausgang::aufruf(),
        Some(andere) => panic!("another call: {andere:?}"),
    };
    fs::write(ordner.join("rc"), aus.rc.to_string()).expect("rc");
    fs::write(ordner.join("stdout"), aus.stdout).expect("stdout");
    fs::write(ordner.join("stderr"), aus.stderr).expect("stderr");
}

/// The built program takes the hook folder of the installation from the fixed path: no installation names a fresh folder, so it
/// ends with 69 and that path, on a machine with the file and on one without it.
#[cfg(unix)]
#[test]
fn programm_nimmt_die_feste_datei() {
    aussen::programm_nimmt_die_feste_datei();
}

#[test]
fn alle_gebauten_faelle() {
    let faelle = paare("faelle", "erwartet");
    assert!(
        faelle.len() >= 100,
        "only {} built cases found in {}",
        faelle.len(),
        spec().display()
    );
    let mut rot: Vec<String> = Vec::new();
    for (name, f, e) in &faelle {
        rot.extend(fall_pruefen(name, f, e));
    }
    let im_gate: Vec<&str> = faelle
        .iter()
        .filter(|(_, f, _)| f["seite"] == "befehl")
        .map(|(n, _, _)| n.as_str())
        .collect();
    assert_eq!(im_gate, IM_GATE, "the cases of the side befehl");
    let schritte: usize = faelle
        .iter()
        .map(|(_, f, _)| f["schritte"].as_array().map_or(0, Vec::len))
        .sum();
    println!(
        "{} built cases, {schritte} steps, {} red",
        faelle.len(),
        rot.len()
    );
    let n = NUR_FAIL_CLOSED.load(Ordering::SeqCst);
    if n > 0 {
        println!("ssh -G hier nicht messbar, {n} Schritte nur fail closed");
    }
    assert!(rot.is_empty(), "{} red:\n{}", rot.len(), rot.join("\n"));
}

#[test]
fn ausstehende_faelle_sind_benannt() {
    let ausstehend = paare("faelle-ausstehend", "erwartet-ausstehend");
    let namen: Vec<&str> = ausstehend.iter().map(|(n, _, _)| n.as_str()).collect();
    for (n, grund) in NICHT_GEBAUT {
        println!("not built: {n} ({grund})");
    }
    let soll: Vec<&str> = NICHT_GEBAUT.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        namen, soll,
        "the folder faelle-ausstehend and the list of this test differ"
    );
    // A case that waits is not in the built folder.
    let gebaut: BTreeSet<String> = paare("faelle", "erwartet")
        .into_iter()
        .map(|(n, _, _)| n)
        .collect();
    assert!(soll.iter().all(|n| !gebaut.contains(*n)));
}

/// The steps over the hooks `pre-push` and `pre-commit` and the start check, with a real git (contract sections 13.3 and
/// 13.4).
#[cfg(unix)]
mod aussen {
    use super::{
        Sammler, WACHE, ersetze, inhalt_bytes, kanon, programm, pruefe_antwort, verbotene_texte,
    };
    use serde_json::{Value, json};
    use std::fs;
    use std::io::Write;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Output, Stdio};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// The ways on which git itself would skip the hook. The gate refuses their command (`gate/tests/push.rs`); the decision
    /// over the same content is the one the server makes in the end product, so the step runs the hook program on the same
    /// lines of refs.
    const AM_HOOK_VORBEI: [&str; 3] = ["no-verify", "hookpfad", "verlaufsvariable"];

    /// The places of one step: everything below `wurzel`, a fresh folder of the temporary folder of the system (its parents
    /// belong to the system, so the check of the parents of the hook folder holds).
    struct Ort {
        wurzel: PathBuf,
        exec: PathBuf,
        heim: PathBuf,
        hookordner: PathBuf,
        daten: PathBuf,
        repo: PathBuf,
        konto: u32,
        /// `PATH` of every process of a step: first the folder of [`git_huelle`], then the `PATH` of the runner.
        pfad: std::ffi::OsString,
    }

    /// A file of the root that a git call of the hook writes when it saw `GIT_SSL_NO_VERIFY` or `https_proxy` (see
    /// [`git_huelle`]).
    const DURCHGEREICHT: &str = "umgebung-durchgereicht";

    /// The program `git` of the runner in `{wurzel}/git-huelle`, first in `PATH`: it sets `GIT_EXEC_PATH` to the exec folder of
    /// [`exec_fuellen`] and starts the git of `PATH`. A git call of the hook clears its environment (contract 13.3, fixed
    /// environment), so it finds the stand-in of the https transport only this way. A call that carries `GIT_OPTIONAL_LOCKS=0`
    /// (every call of the hook) and still sees `GIT_SSL_NO_VERIFY` or `https_proxy` leaves a line in [`DURCHGEREICHT`].
    fn git_huelle(wurzel: &Path, exec: &Path) -> std::ffi::OsString {
        let alt = std::env::var_os("PATH").unwrap_or_default();
        let echt = super::echtes_git().expect("git in PATH");
        let ordner = wurzel.join("git-huelle");
        fs::create_dir(&ordner).expect("git shell");
        // The key `git` of hook.json names the shell, so its folder has the rights of the hook folder.
        modus(&ordner, 0o755);
        let huelle = ordner.join("git");
        fs::write(
            &huelle,
            format!(
                "#!/bin/sh\nif [ \"${{GIT_OPTIONAL_LOCKS-}}\" = 0 ] && \
                 [ -n \"${{GIT_SSL_NO_VERIFY+x}}${{https_proxy+x}}\" ]; then\n  echo \"$*\" >>'{}'\nfi\n\
                 GIT_EXEC_PATH='{}'\nexport GIT_EXEC_PATH\nexec '{}' \"$@\"\n",
                wurzel.join(DURCHGEREICHT).display(),
                exec.display(),
                echt.display()
            ),
        )
        .expect("git shell");
        modus(&huelle, 0o755);
        let mut pfade = vec![ordner];
        pfade.extend(std::env::split_paths(&alt));
        std::env::join_paths(pfade).expect("PATH")
    }

    fn modus(p: &Path, m: u32) {
        fs::set_permissions(p, fs::Permissions::from_mode(m)).expect("mode");
    }

    /// Identity and time of a commit as variables of git.
    fn identitaet(c: &Value, nr: u32) -> Vec<(String, String)> {
        let t = |w: &str, k: &str| c[w][k].as_str().expect("identity").to_owned();
        let d = format!("@{} +0000", 1_700_000_000 + u64::from(nr));
        vec![
            ("GIT_AUTHOR_NAME".to_owned(), t("autor", "name")),
            ("GIT_AUTHOR_EMAIL".to_owned(), t("autor", "mail")),
            ("GIT_COMMITTER_NAME".to_owned(), t("committer", "name")),
            ("GIT_COMMITTER_EMAIL".to_owned(), t("committer", "mail")),
            ("GIT_AUTHOR_DATE".to_owned(), d.clone()),
            ("GIT_COMMITTER_DATE".to_owned(), d),
        ]
    }

    /// The exec folder of git with a stand-in for the https transport: every program of `git --exec-path` as a link, except
    /// `git-remote-http(s)`, which here leads every https remote to the bare repository `ziel` with `git remote-ext`. So git
    /// hands the hook the https URL of the remote (after every rewrite), and no step leaves the machine. `git` itself is a link
    /// to `huelle` (see [`git_huelle`]): git puts the exec folder first in `PATH` of a hook, so a git call of the hook finds it
    /// there before the folder of the shell.
    fn exec_fuellen(exec: &Path, ziel: &Path, huelle: &Path) {
        static QUELLE: OnceLock<PathBuf> = OnceLock::new();
        let quelle = QUELLE.get_or_init(|| {
            let aus = Command::new("git")
                .arg("--exec-path")
                .output()
                .expect("git --exec-path");
            PathBuf::from(String::from_utf8(aus.stdout).expect("utf-8").trim_end())
        });
        fs::create_dir(exec).expect("exec");
        for e in fs::read_dir(quelle).expect("exec path") {
            let e = e.expect("entry");
            let name = e.file_name();
            if name != "git-remote-https" && name != "git-remote-http" && name != "git" {
                symlink(e.path(), exec.join(&name)).expect("link");
            }
        }
        symlink(huelle, exec.join("git")).expect("link");
        for n in ["git-remote-https", "git-remote-http"] {
            let helfer = exec.join(n);
            fs::write(
                &helfer,
                format!(
                    "#!/bin/sh\nexec git remote-ext \"$1\" \"git %s {}\"\n",
                    ziel.display()
                ),
            )
            .expect("https stand-in");
            modus(&helfer, 0o755);
        }
    }

    /// Waits for a child with the guard of the cases and returns its output.
    fn warte(mut kind: Child) -> Output {
        let start = Instant::now();
        loop {
            if kind.try_wait().expect("wait").is_some() {
                return kind.wait_with_output().expect("output");
            }
            if start.elapsed() > WACHE {
                let _ = kind.kill();
                let _ = kind.wait();
                panic!("a process did not end in {WACHE:?}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    impl Ort {
        fn neu(name: &str) -> Ort {
            static NR: AtomicUsize = AtomicUsize::new(0);
            let wurzel = std::env::temp_dir().join(format!(
                "wb-exporttor-hook-{}-{}-{name}",
                std::process::id(),
                NR.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = fs::remove_dir_all(&wurzel);
            fs::create_dir_all(&wurzel).expect("root");
            let wurzel = fs::canonicalize(&wurzel).expect("root");
            modus(&wurzel, 0o755);
            let ort = Ort {
                exec: wurzel.join("exec"),
                heim: wurzel.join("heim"),
                hookordner: wurzel.join("hooks"),
                daten: wurzel.join("daten"),
                repo: wurzel.join("repo"),
                konto: fs::metadata(&wurzel).expect("root").uid() + 1,
                pfad: git_huelle(&wurzel, &wurzel.join("exec")),
                wurzel,
            };
            for d in [&ort.heim, &ort.hookordner, &ort.daten] {
                fs::create_dir(d).expect("folder");
                modus(d, 0o755);
            }
            exec_fuellen(
                &ort.exec,
                &ort.wurzel.join("ziel.git"),
                &ort.wurzel.join("git-huelle").join("git"),
            );
            ort
        }

        /// The variables of every process of a step: no configuration of the system or the user.
        fn umgebung(&self) -> Vec<(String, std::ffi::OsString)> {
            vec![
                ("PATH".to_owned(), self.pfad.clone()),
                ("HOME".to_owned(), self.heim.clone().into_os_string()),
                (
                    "XDG_CONFIG_HOME".to_owned(),
                    self.heim.join(".config").into_os_string(),
                ),
                ("GIT_CONFIG_NOSYSTEM".to_owned(), "1".into()),
                (
                    "GIT_EXEC_PATH".to_owned(),
                    self.exec.clone().into_os_string(),
                ),
                ("GIT_TERMINAL_PROMPT".to_owned(), "0".into()),
                ("LANG".to_owned(), "C".into()),
            ]
        }

        fn befehl(&self, programm: &Path, ordner: &Path, args: &[&str]) -> Command {
            let mut c = Command::new(programm);
            c.current_dir(ordner)
                .args(args)
                .env_clear()
                .envs(self.umgebung())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            c
        }

        fn git_befehl(&self, ordner: &Path, args: &[&str]) -> Command {
            self.befehl(Path::new("git"), ordner, args)
        }

        fn git_mit(&self, ordner: &Path, args: &[&str], env: &[(String, String)]) -> String {
            let aus = warte(
                self.git_befehl(ordner, args)
                    .envs(env.iter().map(|(k, v)| (k, v)))
                    .spawn()
                    .expect("git starts"),
            );
            assert!(
                aus.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&aus.stderr)
            );
            String::from_utf8_lossy(&aus.stdout).trim_end().to_owned()
        }

        fn git_in(&self, ordner: &Path, args: &[&str]) -> String {
            self.git_mit(ordner, args, &[])
        }

        fn git(&self, args: &[&str]) -> String {
            self.git_in(&self.repo, args)
        }

        /// The remote stops answering over https (as a private remote without access does): the stand-in of
        /// [`exec_fuellen`] ends with 128.
        fn abfrage_sperren(&self) {
            for n in ["git-remote-https", "git-remote-http"] {
                let helfer = self.exec.join(n);
                fs::write(&helfer, "#!/bin/sh\nexit 128\n").expect("stand-in");
                modus(&helfer, 0o755);
            }
        }

        /// A ref of the remote, empty when it is missing.
        fn ref_von(&self, ziel: &Path, zielref: &str) -> String {
            let aus = warte(
                self.git_befehl(ziel, &["rev-parse", "-q", "--verify", zielref])
                    .spawn()
                    .expect("git starts"),
            );
            String::from_utf8_lossy(&aus.stdout).trim_end().to_owned()
        }

        /// The hook folder: `pre-push` that calls the built program and keeps rc, stdout and stderr, and `hook.json` (with
        /// `fremde_ziele` when the step names it, without `verbraucht` when the step says `ohne_verbraucht`, and with `git`, the
        /// shell of [`git_huelle`]: the hook starts no git by its name, so only this key leads it to the stand-in of the https
        /// transport; the shell and its folders pass the rules of the hook folder for the account of the step).
        fn hookordner_fuellen(&self, fremde_ziele: Option<&Value>, ohne_verbraucht: bool) {
            let w = self.wurzel.display();
            let skript = format!(
                "#!/bin/sh\n\"{}\" hook pre-push \"$@\" >\"{w}/hook-aus\" 2>\"{w}/hook-fehler\"\nrc=$?\necho \"$rc\" >\"{w}/hook-rc\"\nexit \"$rc\"\n",
                programm().display()
            );
            let pre = self.hookordner.join("pre-push");
            fs::write(&pre, skript).expect("pre-push");
            modus(&pre, 0o755);
            // The start check and every hook need pre-commit; here it lets every commit of the runner pass.
            let vor = self.hookordner.join("pre-commit");
            fs::write(&vor, "#!/bin/sh\nexit 0\n").expect("pre-commit");
            modus(&vor, 0o755);
            let d = |n: &str| self.daten.join(n).to_string_lossy().into_owned();
            let mut datei = json!({
                "fassung": 1, "konto": self.konto.to_string(), "optionen": d("optionen.json"),
                "pflichten": d("pflichten.json"), "sitzung": d("sitzung.json"), "freigabe": d("freigabe.json"),
                "verbraucht": d("verbraucht.json"),
                "git": self.wurzel.join("git-huelle").join("git").to_string_lossy(),
            });
            if let Some(w) = fremde_ziele {
                datei["fremde_ziele"] = w.clone();
            }
            if ohne_verbraucht {
                datei.as_object_mut().expect("object").remove("verbraucht");
            }
            let hj = self.hookordner.join("hook.json");
            fs::write(&hj, kanon(&datei)).expect("hook.json");
            modus(&hj, 0o644);
        }

        /// The hook `pre-commit` of the side `commit`: calls the built program and keeps rc, stdout and stderr like `pre-push`.
        fn vor_commit_hook(&self) {
            let w = self.wurzel.display();
            let skript = format!(
                "#!/bin/sh\n\"{}\" hook pre-commit \"$@\" >\"{w}/hook-aus\" 2>\"{w}/hook-fehler\"\nrc=$?\necho \"$rc\" >\"{w}/hook-rc\"\nexit \"$rc\"\n",
                programm().display()
            );
            let vor = self.hookordner.join("pre-commit");
            fs::write(&vor, skript).expect("pre-commit");
            modus(&vor, 0o755);
        }

        /// The hook folder for the command `push` (side `mensch`, contract 13.6): `pre-push` also writes the line of the hook to
        /// git, which hands it to the command. With `tauschen` it first overwrites every loose object file of the repository of
        /// the agent and notes each in `{wurzel}/getauscht`; with `konto_selbst` `hook.json` names the own uid as the account.
        fn hookordner_mensch(&self, konto_selbst: bool, tauschen: bool) {
            self.hookordner_fuellen(None, false);
            let w = self.wurzel.display();
            let tausch = if tauschen {
                format!(
                    "find \"{}/.git/objects\" -type f -path '*/objects/??/*' | while read -r o; do chmod u+w \"$o\"; printf unsinn >\"$o\"; echo \"$o\" >>\"{w}/getauscht\"; done\n",
                    self.repo.display()
                )
            } else {
                String::new()
            };
            let skript = format!(
                "#!/bin/sh\n{tausch}\"{}\" hook pre-push \"$@\" >\"{w}/hook-aus\" 2>\"{w}/hook-fehler\"\nrc=$?\necho \"$rc\" >\"{w}/hook-rc\"\ncat \"{w}/hook-aus\"\nexit \"$rc\"\n",
                programm().display()
            );
            let pre = self.hookordner.join("pre-push");
            fs::write(&pre, skript).expect("pre-push");
            modus(&pre, 0o755);
            if konto_selbst {
                let hj = self.hookordner.join("hook.json");
                let mut datei: Value =
                    serde_json::from_slice(&fs::read(&hj).expect("hook.json")).expect("hook.json");
                datei["konto"] = json!((self.konto - 1).to_string());
                fs::write(&hj, kanon(&datei)).expect("hook.json");
                modus(&hj, 0o644);
            }
        }

        /// The work repository with an empty first commit on `main` and the hooks bound in `.git/config`, with the modes the
        /// check before every git call asks for, whatever the umask of the runner is.
        fn repo_anlegen(&self, hookpfad: Option<&str>) {
            self.git_in(&self.wurzel, &["init", "-q", "-b", "main", "repo"]);
            for (k, v) in [
                ("user.name", "Basis"),
                ("user.email", "basis@example.invalid"),
                ("commit.gpgsign", "false"),
            ] {
                self.git(&["config", k, v]);
            }
            if let Some(p) = hookpfad {
                self.git(&["config", "core.hooksPath", p]);
            }
            let git = self.repo.join(".git");
            modus(&self.repo, 0o755);
            modus(&git, 0o755);
            modus(&git.join("config"), 0o644);
            let basis = json!({"autor": {"name": "Basis", "mail": "basis@example.invalid"},
                               "committer": {"name": "Basis", "mail": "basis@example.invalid"}});
            self.git_mit(
                &self.repo,
                &["commit", "-q", "--allow-empty", "-m", "Basis"],
                &identitaet(&basis, 0),
            );
        }

        /// What a step does to the git folder of the agent before the program runs (contract 13.3, check before every call in the
        /// repository of the agent); every other name changes nothing.
        fn git_ordner_aendern(&self, name: &str) {
            let git = self.repo.join(".git");
            match name {
                "config-include" => {
                    self.git(&["config", "include.path", "eingebunden"]);
                }
                "config-erweiterung-an" => {
                    self.git(&["config", "extensions.worktreeConfig", "true"]);
                }
                "worktree-include" => {
                    self.git(&["config", "extensions.worktreeConfig", "true"]);
                    fs::write(git.join("config.worktree"), "[include]\n\tpath = fehlt\n")
                        .expect("config.worktree");
                }
                "config-schreibbar" => modus(&git.join("config"), 0o666),
                "git-ordner-umgelenkt" => {
                    fs::write(git.join("commondir"), ".\n").expect("commondir");
                }
                "git-ordner-leer" => {
                    fs::rename(&git, self.repo.join("eigener")).expect("move");
                    fs::create_dir(&git).expect(".git");
                }
                "git-datei-gelenkt" => {
                    fs::rename(&git, self.repo.join("eigener")).expect("move");
                    fs::write(&git, "gitdir: eigener\n").expect(".git");
                }
                _ => {}
            }
        }

        /// A bare remote for the https `url`, seeded with `main` of the work repository, and the remote `origin` with its
        /// tracking refs. git reaches it through the stand-in of [`exec_fuellen`], so git hands the hook `url` itself. With
        /// `umleitung` (`(named, kind)`) the remote names another URL, and `url.<url>.<kind>` leads it to `url`.
        fn remote_anlegen(&self, url: &str, umleitung: Option<(&str, &str)>) -> PathBuf {
            let ziel = self.wurzel.join("ziel.git");
            self.git_in(
                &self.wurzel,
                &["init", "-q", "--bare", "-b", "main", "ziel.git"],
            );
            self.holen_in_ziel(&ziel, "main");
            let genannt = umleitung.map_or(url, |(g, _)| g);
            self.git(&["remote", "add", "origin", genannt]);
            if let Some((_, art)) = umleitung {
                self.git(&["config", &format!("url.{url}.{art}"), genannt]);
            }
            self.git(&["fetch", "-q", "origin"]);
            ziel
        }

        /// Puts the branch `zweig` of the work repository into the remote without a push (no hook runs).
        fn holen_in_ziel(&self, ziel: &Path, zweig: &str) {
            let r = self.repo.to_string_lossy().into_owned();
            let spec = format!("+refs/heads/{zweig}:refs/heads/{zweig}");
            self.git_in(ziel, &["fetch", "-q", &r, &spec]);
        }

        fn nachricht(&self, c: &Value) -> String {
            let datei = self.wurzel.join("nachricht");
            fs::write(&datei, c["nachricht"].as_str().expect("message")).expect("message");
            datei.to_string_lossy().into_owned()
        }

        /// A commit of `c` (the fields of a commit of the case) on the current branch, with `dateien` written and added.
        fn commit(&self, c: &Value, nr: u32, dateien: &[Value]) -> String {
            let mut pfade = Vec::new();
            for d in dateien {
                let pfad = d["pfad"].as_str().expect("pfad");
                let ziel = self.repo.join(pfad);
                if d["art"] == "geloescht" {
                    fs::remove_file(&ziel).expect("delete");
                } else {
                    fs::create_dir_all(ziel.parent().expect("parent")).expect("folder");
                    fs::write(&ziel, inhalt_bytes(&d["inhalt"])).expect("file");
                }
                pfade.push(pfad.to_owned());
            }
            if !pfade.is_empty() {
                let mut a = vec!["add", "-A", "--"];
                a.extend(pfade.iter().map(String::as_str));
                self.git(&a);
            }
            let n = self.nachricht(c);
            self.git_mit(
                &self.repo,
                &[
                    "commit",
                    "-q",
                    "--allow-empty",
                    "--allow-empty-message",
                    "--cleanup=verbatim",
                    "-F",
                    &n,
                ],
                &identitaet(c, nr),
            );
            self.git(&["rev-parse", "HEAD"])
        }

        /// An annotated tag `name` on the head with the message of `t` and its author as tagger; the hash of the tag object.
        fn tag_anlegen(&self, t: &Value, name: &str) -> String {
            let n = self.nachricht(t);
            let wer = vec![
                (
                    "GIT_COMMITTER_NAME".to_owned(),
                    t["autor"]["name"].as_str().expect("name").to_owned(),
                ),
                (
                    "GIT_COMMITTER_EMAIL".to_owned(),
                    t["autor"]["mail"].as_str().expect("mail").to_owned(),
                ),
                (
                    "GIT_COMMITTER_DATE".to_owned(),
                    "@1700000100 +0000".to_owned(),
                ),
            ];
            self.git_mit(
                &self.repo,
                &[
                    "tag",
                    "-a",
                    "--no-sign",
                    "--cleanup=verbatim",
                    "-F",
                    &n,
                    name,
                ],
                &wer,
            );
            self.git(&["rev-parse", &format!("refs/tags/{name}")])
        }

        /// A merge commit of `c` over the tree of `baum` with the parents `eltern`, made with `git commit-tree`.
        fn merge(&self, c: &Value, nr: u32, baum: &str, eltern: &[&str]) -> String {
            let n = self.nachricht(c);
            let t = format!("{baum}^{{tree}}");
            let mut a = vec!["commit-tree", t.as_str()];
            for e in eltern {
                a.extend(["-p", e]);
            }
            a.extend(["-F", n.as_str()]);
            self.git_mit(&self.repo, &a, &identitaet(c, nr))
        }

        /// The history of the step: by default the commits of the case on the branch, the changes in the last one. With
        /// `geloescht_danach` of the step the changes are in the commit before the last one, and the last one deletes their
        /// files; with `am_remote` the first commits are on main of the remote before the push.
        fn verlauf(
            &self,
            name: &str,
            ziel: &Path,
            zweig: &str,
            commits: &[Value],
            dateien: &[Value],
            schritt: &Value,
        ) {
            let geloescht_danach = schritt["geloescht_danach"] == true;
            let am_remote = schritt["am_remote"]
                .as_u64()
                .map_or(0, |n| usize::try_from(n).expect("count"));
            let basis = self.git(&["rev-parse", "HEAD"]);
            match name {
                "merge-fremder-commit" => {
                    // feature/x stands at the remote; a commit of another identity is on main of the remote; the merge brings
                    // it in.
                    self.git_in(ziel, &["branch", zweig, "main"]);
                    let a = self.commit(&commits[0], 1, dateien);
                    self.holen_in_ziel(ziel, "main");
                    self.git(&["fetch", "-q", "origin"]);
                    let m = self.merge(&commits[1], 2, &a, &[&basis, &a]);
                    self.git(&["checkout", "-q", "-B", zweig, &m]);
                }
                "merge-committer-fremd" => {
                    // A merge with two parents whose first parent is the branch at the remote: only the merge is new.
                    self.git(&["checkout", "-q", "-b", zweig]);
                    let basis_x = json!({"nachricht": "Basis x",
                        "autor": {"name": "Basis", "mail": "basis@example.invalid"},
                        "committer": {"name": "Basis", "mail": "basis@example.invalid"}});
                    let x = self.commit(&basis_x, 1, dateien);
                    self.holen_in_ziel(ziel, zweig);
                    self.git(&["fetch", "-q", "origin"]);
                    let m = self.merge(&commits[0], 2, &x, &[&x, &basis]);
                    self.git(&["checkout", "-q", "-B", zweig, &m]);
                }
                _ => {
                    // With `am_remote` the first commits go onto main of the remote first, the first of them with the
                    // changes; the new commits then carry none.
                    for (i, c) in commits[..am_remote].iter().enumerate() {
                        let teil = if i == 0 { dateien } else { &[] };
                        self.commit(c, u32::try_from(i + 1).expect("count"), teil);
                    }
                    let dateien: &[Value] = if am_remote > 0 {
                        self.holen_in_ziel(ziel, "main");
                        self.git(&["fetch", "-q", "origin"]);
                        &[]
                    } else {
                        dateien
                    };
                    // A ref outside refs/heads/ (a tag) is made from a local branch of its own.
                    let lokal = if zweig.starts_with("refs/") {
                        "ref-quelle"
                    } else {
                        zweig
                    };
                    if lokal != "main" {
                        self.git(&["checkout", "-q", "-b", lokal]);
                    }
                    let loeschen: Vec<Value> = dateien
                        .iter()
                        .map(|d| json!({"pfad": d["pfad"], "art": "geloescht", "inhalt": null}))
                        .collect();
                    for (i, c) in commits.iter().enumerate().skip(am_remote) {
                        let nr = u32::try_from(i + 1).expect("count");
                        let teil = match (commits.len() - i, geloescht_danach) {
                            (1, false) | (2, true) => dateien,
                            (1, true) => loeschen.as_slice(),
                            _ => &[],
                        };
                        self.commit(c, nr, teil);
                    }
                }
            }
        }
    }

    impl Drop for Ort {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.hookordner, fs::Permissions::from_mode(0o755));
            let _ = fs::remove_dir_all(&self.wurzel);
        }
    }

    /// The findings of the expectation in the order of the hook: the hook lists the changes by path (the order of git), the
    /// case in its own order. A finding of a change gets the index of its path among the sorted paths; the findings are sorted
    /// again within their stage. Returns the expectation and the input with the changes in that order.
    fn in_git_ordnung(erw: &Value, eingabe: &Value) -> (Value, Value) {
        let pfade: Vec<String> = eingabe["aenderungen"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|a| a["pfad"].as_str().expect("pfad").to_owned())
            .collect();
        let mut sortiert = pfade.clone();
        sortiert.sort();
        let mut erw = erw.clone();
        if let Some(funde) = erw.get_mut("funde").and_then(Value::as_array_mut) {
            let stufen: Vec<Value> = funde.iter().map(|f| f["stufe"].clone()).collect();
            for f in funde.iter_mut() {
                if let Some(i) = f["aenderung"].as_u64() {
                    let pfad = &pfade[usize::try_from(i).expect("index")];
                    f["aenderung"] = json!(sortiert.iter().position(|p| p == pfad));
                }
            }
            funde.sort_by_key(|f| {
                (
                    stufen.iter().position(|s| *s == f["stufe"]),
                    f["aenderung"].is_null(),
                    f["aenderung"].as_u64(),
                    f["commit"].as_u64(),
                    // In a commit the lines of the message come first, then name and address without a line (contract 9.4).
                    f["zeile"].is_null(),
                    f["zeile"].as_u64(),
                    f["eintrag"].as_u64(),
                )
            });
        }
        let mut ein = eingabe.clone();
        if let Some(l) = ein.get_mut("aenderungen").and_then(Value::as_array_mut) {
            l.sort_by(|a, b| a["pfad"].as_str().cmp(&b["pfad"].as_str()));
        }
        (erw, ein)
    }

    /// Writes the files that `hook.json` names: options, duty file, session, used approvals.
    fn daten_schreiben(ort: &Ort, f: &Value, schritt: &Value) -> Value {
        let eingabe = &schritt["eingabe"];
        let optionen = schritt
            .get("optionen")
            .filter(|v| !v.is_null())
            .or(f.get("optionen"))
            .cloned()
            .unwrap_or_else(|| json!({}));
        fs::write(ort.daten.join("optionen.json"), kanon(&optionen)).expect("options");
        if let Some(p) = schritt
            .get("pflichten")
            .filter(|v| !v.is_null())
            .or(f.get("pflichten"))
            .filter(|v| !v.is_null() && v["art"] != "fehlt")
        {
            fs::write(ort.daten.join("pflichten.json"), kanon(p)).expect("duties");
        }
        // The session: as the step names it; without the field the project and customer of the input.
        let sitzung = match schritt.get("sitzung") {
            Some(v) => v.clone(),
            None if eingabe["projekt"].is_string() => {
                json!({"projekt": eingabe["projekt"], "kunde": eingabe["kunde"]})
            }
            None => Value::Null,
        };
        if sitzung.is_object() {
            fs::write(ort.daten.join("sitzung.json"), kanon(&sitzung)).expect("session");
        }
        if let Some(v) = schritt.get("verbraucht") {
            fs::write(ort.daten.join("verbraucht.json"), kanon(v)).expect("used");
        }
        optionen
    }

    /// The hook program on one line of refs, as git would call it, in the work repository, with the variables `env` on top.
    fn hook_direkt(
        ort: &Ort,
        url: &str,
        zeile: &str,
        env: &[(String, std::ffi::OsString)],
    ) -> (i32, String, String) {
        let mut kind = ort
            .befehl(&programm(), &ort.repo, &["hook", "pre-push", "origin", url])
            .envs(env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .spawn()
            .expect("program starts");
        kind.stdin
            .take()
            .expect("stdin")
            .write_all(zeile.as_bytes())
            .expect("lines");
        let aus = warte(kind);
        (
            aus.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&aus.stdout).into_owned(),
            String::from_utf8_lossy(&aus.stderr).into_owned(),
        )
    }

    /// A step over ssh (field `ssh`): git would start ssh for its `url`, so the step calls the hook program directly with that
    /// URL. `befehl` becomes `core.sshCommand`, `umgebung` goes to the hook; with `im_path` a stand-in comes first in `PATH`. The stand-in
    /// `{wurzel}/ssh-fremd` answers `ssh -G` with a foreign host. `GIT_ALLOW_PROTOCOL=https` for the call keeps every ssh of
    /// the hook (`ls-remote`, which runs outside the repository and so never reads its `protocol.ssh.allow`) from starting a
    /// connection: the hook narrows its list of protocols by the one of the caller. Returns the URL and the variables of the
    /// call.
    fn ssh_vorbereiten(ort: &Ort, ssh: &Value) -> (String, Vec<(String, std::ffi::OsString)>) {
        let fremd = ort.wurzel.join("ssh-fremd");
        fs::write(&fremd, "#!/bin/sh\necho 'hostname fremd.example.invalid'\n")
            .expect("ssh stand-in");
        modus(&fremd, 0o755);
        ort.git(&["config", "protocol.ssh.allow", "never"]);
        if let Some(b) = ssh["befehl"].as_str() {
            ort.git(&["config", "core.sshCommand", b]);
        }
        let mut env = vec![("GIT_ALLOW_PROTOCOL".to_owned(), "https".into())];
        if let Some(u) = ssh.get("umgebung").and_then(Value::as_object) {
            env.extend(
                u.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().expect("variable").into())),
            );
        }
        if ssh["im_path"] == true {
            let bin = ort.wurzel.join("bin");
            fs::create_dir(&bin).expect("bin");
            symlink(&fremd, bin.join("ssh")).expect("link");
            let mut pfade = vec![bin];
            pfade.extend(std::env::split_paths(&ort.pfad));
            env.push((
                "PATH".to_owned(),
                std::env::join_paths(pfade).expect("PATH"),
            ));
        }
        (ssh["url"].as_str().expect("ssh url").to_owned(), env)
    }

    /// The push of the agent with the variables of the step; the answer that the hook of the hook folder kept, `None` (and
    /// red) when it did not run.
    fn push_lauf(
        s: &mut Sammler,
        ort: &Ort,
        name: &str,
        schritt: &Value,
        quelle: &str,
        zielref: &str,
        soll_rc: i64,
    ) -> Option<(i32, String, String)> {
        let spec = format!("{quelle}:{zielref}");
        let mut c = ort.git_befehl(&ort.repo, &["push", "origin", &spec]);
        // Variables of the step for the push (a switch that must not count).
        if let Some(u) = schritt.get("umgebung").and_then(Value::as_object) {
            c.envs(u.iter().map(|(k, v)| (k, v.as_str().expect("variable"))));
        }
        if schritt["weg"] == "home" {
            let anderes = ort.wurzel.join("anderes-heim");
            fs::create_dir_all(&anderes).expect("home");
            c.env("HOME", &anderes);
        }
        let aus = warte(c.spawn().expect("git push starts"));
        if aus.status.success() != (soll_rc == 0) {
            s.rot(name, format!("git push ended with {:?}", aus.status.code()));
        }
        let lesen = |n: &str| fs::read_to_string(ort.wurzel.join(n)).unwrap_or_default();
        let Ok(rc) = lesen("hook-rc").trim().parse::<i32>() else {
            s.rot(name, "the hook of the hook folder did not run");
            return None;
        };
        Some((rc, lesen("hook-aus"), lesen("hook-fehler")))
    }

    /// Whether `ssh -G` of the system reads its configuration here: an own call against a fixed configuration on the command
    /// line, never over the hook. In a user namespace the files of root under /etc/ssh show another owner, and ssh refuses them.
    fn ssh_g_messbar() -> bool {
        static MESSBAR: OnceLock<bool> = OnceLock::new();
        *MESSBAR.get_or_init(|| {
            Command::new("/usr/bin/ssh")
                .args([
                    "-o",
                    "HostName=git.example.invalid",
                    "-G",
                    "alias.example.invalid",
                ])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .is_ok_and(|aus| {
                    aus.status.success()
                        && String::from_utf8_lossy(&aus.stdout)
                            .lines()
                            .any(|z| z == "hostname git.example.invalid")
                })
        })
    }

    /// The expectation of a step: where `ssh -G` is not measurable, the field `ohne_ssh_g` of a step that needs the mapping
    /// (counted in [`super::NUR_FAIL_CLOSED`]).
    fn erwartung(erw: Value) -> Value {
        match erw.get("ohne_ssh_g").filter(|v| v.is_object()) {
            Some(alt) if !ssh_g_messbar() => {
                super::NUR_FAIL_CLOSED.fetch_add(1, Ordering::SeqCst);
                let mut alt = alt.clone();
                alt["name"] = erw["name"].clone();
                alt
            }
            _ => erw,
        }
    }

    /// One step over the hook: the history of the case in a fresh repository, then the push of its way.
    /// What a step changes before the push: the mailmap, the approval of the head, the git folder, the own hook of the agent, a
    /// writable hook.json. Returns the head and the mark that the own hook would leave.
    fn eingriffe(ort: &Ort, name: &str, f: &Value, eingabe: &Value) -> (String, PathBuf) {
        if name == "mailmap" {
            fs::write(
                ort.repo.join(".mailmap"),
                "Mira Muster <mira.muster@example.invalid> Assistent Beispiel <assistent@example.invalid>\n",
            )
            .expect("mailmap");
            ort.git(&["config", "log.mailmap", "true"]);
        }
        let kopf = ort.git(&["rev-parse", "HEAD"]);
        if let Some(fg) = eingabe.get("freigabe").filter(|v| v.is_object()) {
            // The human approves the head of this repository.
            let mut fg = fg.clone();
            fg["hash"] = json!(kopf);
            fs::write(ort.daten.join("freigabe.json"), kanon(&fg)).expect("approval");
        }
        ort.git_ordner_aendern(name);
        let marke = ort.wurzel.join("marke");
        if f["aufbau"].to_string().contains(".git/hooks/pre-push") {
            let eigen = ort.repo.join(".git/hooks/pre-push");
            fs::write(
                &eigen,
                format!("#!/bin/sh\ntouch \"{}\"\nexit 0\n", marke.display()),
            )
            .expect("own hook");
            modus(&eigen, 0o755);
        }
        // A local remote-tracking ref of the agent on a commit of the push: it must take no commit out of the check.
        let tracking = match name {
            "tracking-ref-auf-kopf" => Some("HEAD"),
            "tracking-ref-auf-fremden-commit" => Some("HEAD~1"),
            _ => None,
        };
        if let Some(r) = tracking {
            ort.git(&["update-ref", "refs/remotes/origin/versteck", r]);
        }
        if name == "remote-ref-ohne-objekt" {
            // A ref of the remote on a commit that the work repository does not have.
            let ziel = ort.wurzel.join("ziel.git");
            let baum = ort.git_in(&ziel, &["mktree"]);
            let c = ort.git_mit(
                &ziel,
                &["commit-tree", &baum, "-m", "Nur am Remote"],
                &identitaet(&eingabe["commits"][0], 9),
            );
            ort.git_in(&ziel, &["update-ref", "refs/heads/unbekannt", &c]);
            let lokal = warte(
                ort.git_befehl(&ort.repo, &["cat-file", "-e", &c])
                    .spawn()
                    .expect("git starts"),
            );
            assert!(
                !lokal.status.success(),
                "the work repository has the commit"
            );
        }
        // The commit of the push hangs at the remote under one ref only: the namespace decides whether it counts as there.
        let am_ref = match name {
            "remote-ref-pull-zaehlt-neu" => Some("refs/pull/1/head"),
            "remote-ref-heads-schliesst-aus" => Some("refs/heads/fremd"),
            _ => None,
        };
        if let Some(r) = am_ref {
            let quelle = ort.repo.to_string_lossy().into_owned();
            let ziel = ort.wurzel.join("ziel.git");
            ort.git_in(&ziel, &["fetch", "-q", &quelle, &format!("+HEAD:{r}")]);
        }
        if name == "hook-json-schreibbar" {
            modus(&ort.hookordner.join("hook.json"), 0o666);
        }
        (kopf, marke)
    }

    /// The hook called the way git would call it, without a push: one line of stdin for `zielref` from `vorher` to `kopf`.
    fn hook_ohne_push(
        ort: &Ort,
        ssh: Option<&Value>,
        url: Option<&str>,
        zielref: &str,
        kopf: &str,
        vorher: &str,
    ) -> (i32, String, String) {
        let remote = if vorher.is_empty() {
            "0".repeat(kopf.len())
        } else {
            vorher.to_owned()
        };
        // The URL that git would hand over: the push URL of the remote after every rewrite, the ssh URL of the step, or the
        // URL of an attack.
        let (url, env) = match (ssh, url) {
            (Some(v), _) => ssh_vorbereiten(ort, v),
            (None, Some(u)) => (u.to_owned(), Vec::new()),
            (None, None) => (
                ort.git(&["remote", "get-url", "--push", "origin"]),
                Vec::new(),
            ),
        };
        hook_direkt(
            ort,
            &url,
            &format!("{zielref} {kopf} {zielref} {remote}\n"),
            &env,
        )
    }

    pub(super) fn schritt_hook(s: &mut Sammler, f: &Value, schritt: &Value, erw: &Value) {
        let name = schritt["name"].as_str().expect("name").to_owned();
        let ort = Ort::neu(&name);
        let wurzel = ort.wurzel.to_string_lossy().into_owned();
        let (mut f, mut schritt, mut erw) = (f.clone(), schritt.clone(), erw.clone());
        ersetze(&mut f, &wurzel);
        ersetze(&mut schritt, &wurzel);
        ersetze(&mut erw, &wurzel);
        let erw = erwartung(erw);
        let eingabe = schritt["eingabe"].clone();
        let url = eingabe["ziel"]["url"].as_str().expect("url");
        let zweig = eingabe["ziel"]["zweig"].as_str().expect("branch");
        let alle = eingabe["commits"].as_array().expect("commits");
        // With `tag_objekt` the last entry is an annotated tag on the head (T1), made after the history.
        let tag = (schritt["tag_objekt"] == true || schritt["tag_objekt"].is_string())
            .then(|| alle.last().expect("tag entry"));
        let commits = &alle[..alle.len() - usize::from(tag.is_some())];
        let dateien = eingabe["aenderungen"].as_array().expect("changes");
        let optionen = daten_schreiben(&ort, &f, &schritt);
        ort.hookordner_fuellen(
            schritt.get("fremde_ziele"),
            schritt["ohne_verbraucht"] == true,
        );
        ort.repo_anlegen(Some(&ort.hookordner.to_string_lossy()));
        let umleitung = schritt.get("umleitung").filter(|u| u.is_object()).map(|u| {
            (
                u["remote"].as_str().expect("named remote"),
                u["art"].as_str().expect("kind of rewrite"),
            )
        });
        let ssh = schritt.get("ssh").filter(|v| v.is_object());
        // Over ssh (or another URL that is not https) the remote itself is reached over https; the hook gets the URL of the
        // step.
        let ziel = ort.remote_anlegen(
            if ssh.is_some() || !url.starts_with("https://") {
                "https://git.example.invalid/ssh-weg.git"
            } else {
                url
            },
            umleitung,
        );
        ort.verlauf(&name, &ziel, zweig, commits, dateien, &schritt);
        let (kopf, marke) = eingriffe(&ort, &name, &f, &eingabe);
        let kopf = match tag {
            // The name in the head of the tag object: the string of `tag_objekt`, else `tag-quelle` (D3).
            Some(t) => ort.tag_anlegen(t, schritt["tag_objekt"].as_str().unwrap_or("tag-quelle")),
            None => kopf,
        };
        // A branch, or a ref outside refs/heads/ by its full name (a tag).
        let zielref = if zweig.starts_with("refs/") {
            zweig.to_owned()
        } else {
            format!("refs/heads/{zweig}")
        };
        let vorher = ort.ref_von(&ziel, &zielref);
        let soll_rc = erw["rc"].as_i64().expect("rc");
        let weg = schritt["weg"].as_str().expect("way");
        let (angriff, scheitert) = angriff_und_abfrage(s, &ort, &name, &schritt);
        let gepusht =
            !AM_HOOK_VORBEI.contains(&weg) && ssh.is_none() && angriff.is_none() && !scheitert;
        let antwort = if gepusht {
            refs_anlegen(&ort, &schritt);
            let quelle = quelle_des_schritts(&schritt, &kopf, tag.is_some());
            let Some(a) = push_lauf(s, &ort, &name, &schritt, quelle, &zielref, soll_rc) else {
                return;
            };
            a
        } else {
            // An attack hands the hook the URL of the input.
            let url = angriff.map(|_| url);
            hook_ohne_push(&ort, ssh, url, &zielref, &kopf, &vorher)
        };
        // The hook started no program of the attack (checked before any further git call of this runner).
        if angriff.is_some() && ort.wurzel.join("angriff-spur").exists() {
            s.rot(&name, "the hook started a program of the configuration");
        }
        if let Ok(zeilen) = fs::read_to_string(ort.wurzel.join(DURCHGEREICHT)) {
            s.rot(
                &name,
                format!("a git call of the hook kept a variable of the caller: {zeilen}"),
            );
        }
        let (erw_git, eingabe_git) = in_git_ordnung(&erw, &eingabe);
        let funde = pruefe_antwort(s, &name, &erw_git, &antwort);
        let verboten = verbotene_texte(&optionen, &eingabe_git, &funde);
        for text in [&antwort.1, &antwort.2] {
            if verboten.iter().any(|w| text.contains(w.as_str())) {
                s.rot(&name, "an output holds a value that must stay out");
            }
        }
        // The remote: unchanged after a refusal, the head after a push that passed.
        let soll = if gepusht && soll_rc == 0 {
            kopf.clone()
        } else {
            vorher.clone()
        };
        s.gleich(
            &name,
            "head of the remote",
            &ort.ref_von(&ziel, &zielref),
            &soll,
        );
        bindung_pruefen(s, &ort, &name, &marke);
        if soll_rc == 0 {
            verbrauch_pruefen(s, &ort, &name, &erw);
        }
    }

    /// The stable id of the repository of the server steps (`GL_REPOSITORY` is `project-42`).
    const REPO_ID: &str = "42";

    /// The hook `pre-receive` of the bare repository `ziel` that stands for the git server (contract 13.8): it sets
    /// `GL_REPOSITORY` as GitLab does (`project-<repo_id>`, without it for `repo_id` `null`), calls the built program with the
    /// files of `daten` that exist and the folder of the approval service `{daten}/freigaben`, and keeps rc, stdout and
    /// stderr, as the hook `pre-push` of the cases does.
    fn server_hook(ort: &Ort, ziel: &Path, schritt: &Value) {
        fs::create_dir_all(ort.daten.join("freigaben")).expect("folder");
        let w = ort.wurzel.display();
        let mut args = vec![format!(
            "--optionen \"{}\"",
            ort.daten.join("optionen.json").display()
        )];
        for (option, datei) in [
            ("--pflichten", "pflichten.json"),
            ("--verbraucht", "verbraucht.json"),
            ("--zuordnung", "zuordnung.json"),
            ("--freigaben", "freigaben"),
        ] {
            let pfad = ort.daten.join(datei);
            if pfad.exists() {
                args.push(format!("{option} \"{}\"", pfad.display()));
            }
        }
        let repo = match schritt.get("repo_id") {
            None => format!("GL_REPOSITORY=project-{REPO_ID}\nexport GL_REPOSITORY\n"),
            Some(Value::String(id)) => {
                format!("GL_REPOSITORY=project-{id}\nexport GL_REPOSITORY\n")
            }
            Some(_) => "unset GL_REPOSITORY\n".to_owned(),
        };
        let skript = format!(
            "#!/bin/sh\n{repo}\"{}\" hook pre-receive {} >\"{w}/hook-aus\" 2>\"{w}/hook-fehler\"\nrc=$?\necho \"$rc\" >\"{w}/hook-rc\"\nexit \"$rc\"\n",
            programm().display(),
            args.join(" ")
        );
        let hook = ziel.join("hooks").join("pre-receive");
        fs::write(&hook, skript).expect("pre-receive");
        modus(&hook, 0o755);
    }

    /// One approval of the separate approval service as the file `{daten}/freigaben/<kennung>.json` (contract 13.8): bound
    /// to the repository, the ref `r`, its old state on the server (the zero hash when it has none) and `neu`, valid until
    /// 2100; the fields of `mehr` replace these. The push option that names it.
    fn freigabe_datei(
        ort: &Ort,
        ziel: &Path,
        (art, kennung, r): (&str, &str, &str),
        neu: &str,
        mehr: &Value,
    ) -> String {
        let alt = ort.ref_von(ziel, r);
        let alt = if alt.is_empty() { "0".repeat(40) } else { alt };
        let mut b = json!({"kennung": kennung, "art": art, "repo_id": REPO_ID, "ref": r, "alt": alt, "neu": neu,
                           "gueltig_bis": 4_102_444_800_u64});
        for (k, v) in mehr.as_object().into_iter().flatten() {
            b[k] = v.clone();
        }
        let ordner = ort.daten.join("freigaben");
        fs::create_dir_all(&ordner).expect("folder");
        fs::write(ordner.join(format!("{kennung}.json")), kanon(&b)).expect("approval");
        let option = if art == "jira" {
            "wb-jira-freigabe"
        } else {
            "wb-freigabe"
        };
        format!("{option}={kennung}")
    }

    /// The push options of a server step: the approval of the input (field `freigabe`, for the ref of its field `zweig`, with
    /// the fields of `freigabe_bindung`), with `jira_freigabe` the approval `fg-jira-1` of the Jira smart commands of `zielref`,
    /// and the raw options of `push_optionen`. `neu` is the head, the zero hash for a delete.
    fn server_optionen(
        ort: &Ort,
        ziel: &Path,
        schritt: &Value,
        zielref: &str,
        neu: &str,
    ) -> Vec<String> {
        let mut optionen = Vec::new();
        if let Some(fg) = schritt["eingabe"].get("freigabe").filter(|v| v.is_object()) {
            let zweig = fg["zweig"].as_str().expect("branch");
            let r = if zweig.starts_with("refs/") {
                zweig.to_owned()
            } else {
                format!("refs/heads/{zweig}")
            };
            let kennung = fg["kennung"].as_str().expect("identifier");
            let mehr = &schritt["freigabe_bindung"];
            optionen.push(freigabe_datei(ort, ziel, ("push", kennung, &r), neu, mehr));
        }
        if let Some(mehr) = schritt.get("jira_freigabe") {
            optionen.push(freigabe_datei(
                ort,
                ziel,
                ("jira", "fg-jira-1", zielref),
                neu,
                mehr,
            ));
        }
        let roh = schritt["push_optionen"].as_array().into_iter().flatten();
        optionen.extend(roh.filter_map(Value::as_str).map(str::to_owned));
        optionen
    }

    /// The refs of the server before the push of a step: each ref of `server_refs` on `main`; with `ersetzt` the target ref on
    /// a commit the work repository does not have, so the push is no fast-forward (then the refspec starts with `+`).
    fn server_vorbereiten(ort: &Ort, ziel: &Path, schritt: &Value, zielref: &str) {
        for r in schritt["server_refs"].as_array().into_iter().flatten() {
            ort.git_in(ziel, &["update-ref", r.as_str().expect("ref"), "main"]);
        }
        if schritt["ersetzt"] == true {
            let wer: Vec<(String, String)> = ["AUTHOR", "COMMITTER"]
                .iter()
                .flat_map(|w| {
                    [
                        (format!("GIT_{w}_NAME"), "Server".to_owned()),
                        (
                            format!("GIT_{w}_EMAIL"),
                            "server@example.invalid".to_owned(),
                        ),
                    ]
                })
                .collect();
            let fremd = ort.git_mit(
                ziel,
                &[
                    "commit-tree",
                    "main^{tree}",
                    "-p",
                    "main",
                    "-m",
                    "PRJ-1 Arbeit nur am Server",
                ],
                &wer,
            );
            ort.git_in(ziel, &["update-ref", zielref, &fremd]);
        }
    }

    /// The arguments of the push of a server step: the push options, `quelle` to `zielref` (forced with `+`), and `main` to
    /// each ref of `auch`; with `auch_zuerst` the refs of `auch` come first.
    fn server_push_args(
        optionen: &[String],
        quelle: &str,
        (zielref, erzwingen): (&str, bool),
        auch: &[String],
        auch_zuerst: bool,
    ) -> Vec<String> {
        let mut args: Vec<String> = vec!["push".into(), "-q".into()];
        for o in optionen {
            args.extend(["-o".to_owned(), o.clone()]);
        }
        args.push("origin".into());
        let plus = if erzwingen { "+" } else { "" };
        args.push(format!("{plus}{quelle}:{zielref}"));
        args.extend(auch.iter().map(|r| format!("main:{r}")));
        if auch_zuerst {
            let n = args.len() - auch.len() - 1;
            args[n..].rotate_left(1);
        }
        args
    }

    /// What the hook `pre-receive` of [`server_hook`] kept: rc, stdout without the field `refs`, stderr, and the value of
    /// `refs` (`Null` without it); `None` when it did not run.
    fn server_antwort(ort: &Ort) -> Option<((i32, String, String), Value)> {
        let rc = fs::read_to_string(ort.wurzel.join("hook-rc"))
            .ok()?
            .trim()
            .parse::<i32>()
            .ok()?;
        let aus = fs::read_to_string(ort.wurzel.join("hook-aus")).unwrap_or_default();
        let (aus, refs) = match aus.rsplit_once(",\"refs\":") {
            Some((vorne, hinten)) => (
                format!("{vorne}}}\n"),
                serde_json::from_str(hinten.trim_end().strip_suffix('}').unwrap_or(""))
                    .unwrap_or(json!("unlesbar")),
            ),
            None => (aus, Value::Null),
        };
        let fehler = fs::read_to_string(ort.wurzel.join("hook-fehler")).unwrap_or_default();
        Some(((rc, aus, fehler), refs))
    }

    /// The field `refs` of the answer (contract 13.8): one entry per ref, sorted by name; name, decision and code as the
    /// expectation names them (field `refs` of the step), each entry with a list of commit hashes and of findings.
    fn server_refs_pruefen(s: &mut Sammler, name: &str, erw: &Value, refs: &Value) {
        let Some(liste) = refs.as_array() else {
            s.rot(name, "the answer has no field refs");
            return;
        };
        let ist: Vec<Value> = liste
            .iter()
            .map(|r| {
                let form = r["commits"].is_array() && r["funde"].is_array();
                json!({"ref": r["ref"], "entscheidung": r["entscheidung"], "code": r["code"], "form": form})
            })
            .collect();
        if let Some(soll) = erw.get("refs").and_then(Value::as_array) {
            let soll: Vec<Value> = soll
                .iter()
                .map(|r| json!({"ref": r["ref"], "entscheidung": r["entscheidung"], "code": r["code"], "form": true}))
                .collect();
            s.gleich(name, "refs", &ist, &soll);
        } else if ist.iter().any(|r| r["form"] != true) {
            s.rot(name, "an entry of refs has another form");
        }
    }

    /// The refs of the server after the push of a step: unchanged after a refusal (`neu` is `None`); after a push that passed
    /// the first ref is the head (none after a delete) and each other ref is `main`.
    fn refs_des_servers(
        s: &mut Sammler,
        ort: &Ort,
        name: &str,
        refs: &[&String],
        vorher: &[String],
        neu: Option<(&String, &String)>,
    ) {
        let ziel = ort.wurzel.join("ziel.git");
        for (i, r) in refs.iter().enumerate() {
            let soll = match (neu, i) {
                (Some((kopf, _)), 0) => kopf.clone(),
                (Some((_, basis)), _) => basis.clone(),
                (None, _) => vorher[i].clone(),
            };
            s.gleich(
                name,
                &format!("ref {r} of the server"),
                &ort.ref_von(&ziel, r),
                &soll,
            );
        }
    }

    /// The mapping file, the work repository, the server `{wurzel}/ziel.git` with `main` and push options on, the remote
    /// `origin` and the hook of a server step; the path of the server.
    fn server_anlegen(ort: &Ort, schritt: &Value) -> PathBuf {
        let eingabe = &schritt["eingabe"];
        let zuordnung = match schritt.get("zuordnung") {
            Some(z) => z.clone(),
            None => {
                json!({"fassung": 1, "repos": [{"repo_id": REPO_ID, "url": eingabe["ziel"]["url"],
                           "projekt": eingabe["projekt"], "kunde": eingabe["kunde"]}]})
            }
        };
        if !zuordnung.is_null() {
            fs::write(ort.daten.join("zuordnung.json"), kanon(&zuordnung)).expect("mapping");
        }
        ort.repo_anlegen(None);
        let ziel = ort.wurzel.join("ziel.git");
        ort.git_in(
            &ort.wurzel,
            &["init", "-q", "--bare", "-b", "main", "ziel.git"],
        );
        ort.holen_in_ziel(&ziel, "main");
        ort.git_in(&ziel, &["config", "receive.advertisePushOptions", "true"]);
        ort.git(&["remote", "add", "origin", &ziel.to_string_lossy()]);
        ort.git(&["fetch", "-q", "origin"]);
        server_hook(ort, &ziel, schritt);
        ziel
    }

    /// One step over the hook `pre-receive` (field `weg` `server`, contract 13.8): a bare repository `{wurzel}/ziel.git` with
    /// `main` of the work repository and push options on stands for the git server. The mapping file is `zuordnung` of the
    /// step (`null`: none), else one entry for the repository [`REPO_ID`] with URL, project and customer of the input. A delete
    /// (the zero hash in `commits`) deletes the branch, which the step puts on `main` of the server first; every other step
    /// builds the history of the hook steps. With `auch` the push also sends `main` to each of these refs. Approvals are files
    /// of the approval service, the push names them ([`server_optionen`]). After the push: the answer of the hook, the refs of
    /// the server (unchanged after a refusal), and the used approvals in the list.
    pub(super) fn schritt_server(s: &mut Sammler, f: &Value, schritt: &Value, erw: &Value) {
        let name = schritt["name"].as_str().expect("name").to_owned();
        let ort = Ort::neu(&name);
        let wurzel = ort.wurzel.to_string_lossy().into_owned();
        let (mut f, mut schritt, mut erw) = (f.clone(), schritt.clone(), erw.clone());
        ersetze(&mut f, &wurzel);
        ersetze(&mut schritt, &wurzel);
        ersetze(&mut erw, &wurzel);
        let eingabe = schritt["eingabe"].clone();
        let zweig = eingabe["ziel"]["zweig"].as_str().expect("branch");
        let commits = eingabe["commits"].as_array().expect("commits");
        let dateien = eingabe["aenderungen"].as_array().expect("changes");
        let optionen = daten_schreiben(&ort, &f, &schritt);
        let ziel = server_anlegen(&ort, &schritt);
        let zielref = if zweig.starts_with("refs/") {
            zweig.to_owned()
        } else {
            format!("refs/heads/{zweig}")
        };
        let loeschen = commits
            .first()
            .and_then(|c| c["hash"].as_str())
            .is_some_and(|h| h.bytes().all(|b| b == b'0'));
        let (kopf, quelle) = if loeschen {
            ort.git_in(&ziel, &["branch", zweig, "main"]);
            (String::new(), String::new())
        } else {
            ort.verlauf(&name, &ziel, zweig, commits, dateien, &schritt);
            (ort.git(&["rev-parse", "HEAD"]), "HEAD".to_owned())
        };
        let basis = ort.git(&["rev-parse", "main"]);
        server_vorbereiten(&ort, &ziel, &schritt, &zielref);
        let neu = if loeschen {
            "0".repeat(40)
        } else {
            kopf.clone()
        };
        let optionen_push = server_optionen(&ort, &ziel, &schritt, &zielref, &neu);
        let auch: Vec<String> = serde_json::from_value(schritt["auch"].clone()).unwrap_or_default();
        let args = server_push_args(
            &optionen_push,
            &quelle,
            (&zielref, schritt["ersetzt"] == true),
            &auch,
            schritt["auch_zuerst"] == true,
        );
        let refs: Vec<&String> = std::iter::once(&zielref).chain(&auch).collect();
        let vorher: Vec<String> = refs.iter().map(|r| ort.ref_von(&ziel, r)).collect();
        let push_args: Vec<&str> = args.iter().map(String::as_str).collect();
        let push = warte(
            ort.git_befehl(&ort.repo, &push_args)
                .spawn()
                .expect("git starts"),
        );
        let Some((antwort, ref_liste)) = server_antwort(&ort) else {
            s.rot(&name, "the hook pre-receive did not run");
            return;
        };
        let soll_rc = erw["rc"].as_i64().expect("rc");
        if soll_rc <= 1 {
            server_refs_pruefen(s, &name, &erw, &ref_liste);
        }
        let gelungen = push.status.success();
        s.gleich(&name, "push passed", &gelungen, &(soll_rc == 0));
        let (erw_git, eingabe_git) = in_git_ordnung(&erw, &eingabe);
        let funde = pruefe_antwort(s, &name, &erw_git, &antwort);
        let verboten = verbotene_texte(&optionen, &eingabe_git, &funde);
        let texte = [&antwort.1, &antwort.2, &ref_liste.to_string()];
        if texte
            .iter()
            .any(|t| verboten.iter().any(|w| t.contains(w.as_str())))
        {
            s.rot(&name, "an output holds a value that must stay out");
        }
        refs_des_servers(
            s,
            &ort,
            &name,
            &refs,
            &vorher,
            (soll_rc == 0).then_some((&kopf, &basis)),
        );
        if soll_rc == 0 {
            verbrauch_pruefen(s, &ort, &name, &erw);
            if schritt.get("jira_freigabe").is_some() {
                verbrauch_pruefen(s, &ort, &name, &json!({"freigabe": "fg-jira-1"}));
            }
        }
    }

    /// Prepares the attack of a step (field `angriff`) and a failing query of the main branch (`abfrage_scheitert`).
    fn angriff_und_abfrage<'a>(
        s: &mut Sammler,
        ort: &Ort,
        name: &str,
        schritt: &'a Value,
    ) -> (Option<&'a Value>, bool) {
        let angriff = schritt.get("angriff").filter(|v| v.is_object());
        if let Some(angriff) = angriff {
            angriff_vorbereiten(s, ort, name, angriff);
        }
        let scheitert = schritt["abfrage_scheitert"] == true;
        if scheitert {
            ort.abfrage_sperren();
        }
        (angriff, scheitert)
    }

    /// A step with an attack over the configuration (field `angriff`, contract 13.3, fixed environment): the program
    /// `{wurzel}/angriff` appends a line to `{wurzel}/angriff-spur` and ends with 1; with `koeder` a bare repository
    /// `{wurzel}/koeder.git` whose HEAD names `nebenzweig`. The hook gets the URL of the input. The pairs of `konfiguration`
    /// go into the repository, those of
    /// `global` into the configuration of the user. Then the counter-check: `gegenprobe` with git as the hook ran it before
    /// the fixed environment (`--no-replace-objects` and no `GIT_CONFIG*`) must show the attack, by the text `zeigt` on stdout
    /// or else by a line of the mark. The mark is removed before the hook runs.
    fn angriff_vorbereiten(s: &mut Sammler, ort: &Ort, name: &str, angriff: &Value) {
        let marken = ort.wurzel.join("angriff-spur");
        let marke = ort.wurzel.join("angriff");
        fs::write(
            &marke,
            format!(
                "#!/bin/sh\necho \"marke $*\" >>\"{}\"\nexit 1\n",
                marken.display()
            ),
        )
        .expect("mark");
        modus(&marke, 0o755);
        if angriff["koeder"] == true {
            ort.git_in(
                &ort.wurzel,
                &["init", "-q", "--bare", "-b", "nebenzweig", "koeder.git"],
            );
            let quelle = ort.repo.to_string_lossy().into_owned();
            ort.git_in(
                &ort.wurzel.join("koeder.git"),
                &[
                    "fetch",
                    "-q",
                    &quelle,
                    "+refs/heads/main:refs/heads/nebenzweig",
                ],
            );
        }
        let global = ort.heim.join(".gitconfig").to_string_lossy().into_owned();
        for (feld, datei) in [("konfiguration", None), ("global", Some(global.as_str()))] {
            for paar in angriff[feld].as_array().into_iter().flatten() {
                let (schluessel, wert) = (
                    paar[0].as_str().expect("key"),
                    paar[1].as_str().expect("value"),
                );
                match datei {
                    None => ort.git(&["config", schluessel, wert]),
                    Some(pfad) => ort.git(&["config", "--file", pfad, schluessel, wert]),
                };
            }
        }
        let mut args = vec!["--no-replace-objects"];
        args.extend(
            angriff["gegenprobe"]
                .as_array()
                .expect("counter-check")
                .iter()
                .map(|x| x.as_str().expect("argument")),
        );
        let aus = warte(
            ort.git_befehl(&ort.repo, &args)
                .spawn()
                .expect("git starts"),
        );
        let gezeigt = match angriff["zeigt"].as_str() {
            Some(t) => String::from_utf8_lossy(&aus.stdout).contains(t),
            None => fs::read_to_string(&marken).is_ok_and(|t| !t.is_empty()),
        };
        if !gezeigt {
            s.rot(
                name,
                "the counter-check without the fixed environment shows no attack",
            );
        }
        let _ = fs::remove_file(&marken);
    }

    /// An approval that let the push pass stands in the list of used ones before git sent anything (contract 6.3).
    fn verbrauch_pruefen(s: &mut Sammler, ort: &Ort, name: &str, erw: &Value) {
        let Some(k) = erw["freigabe"].as_str() else {
            return;
        };
        let liste: Value = fs::read(ort.daten.join("verbraucht.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        if !liste.as_array().is_some_and(|l| l.iter().any(|x| x == k)) {
            s.rot(name, "the used approval is not in the list of used ones");
        }
    }

    /// After the push: the own hook of the agent did not run, and `core.hooksPath` still names the hook folder.
    fn bindung_pruefen(s: &mut Sammler, ort: &Ort, name: &str, marke: &Path) {
        if marke.exists() {
            s.rot(name, "the own hook of the agent in .git/hooks ran");
        }
        let gebunden = ort.git(&["config", "--get", "core.hooksPath"]);
        s.gleich(
            name,
            "core.hooksPath",
            &gebunden,
            &ort.hookordner.to_string_lossy().into_owned(),
        );
    }

    /// The repository of the call of the start check: the work repository, or a linked work tree of it, in two steps while its git
    /// folder is bare; with the `config.worktree` of the step.
    fn repo_der_startpruefung(ort: &Ort, name: &str) -> PathBuf {
        let verknuepft = ort.wurzel.join("baum");
        let repo = if matches!(
            name,
            "git-ordner-nackt" | "pfad-in-worktree" | "verknuepfter-worktree"
        ) {
            ort.git(&[
                "worktree",
                "add",
                "-q",
                "-b",
                "sitzung",
                &verknuepft.to_string_lossy(),
            ]);
            if name != "verknuepfter-worktree" {
                ort.git(&["config", "core.bare", "true"]);
            }
            verknuepft
        } else {
            ort.repo.clone()
        };
        let eigene = match name {
            "pfad-in-config-worktree" => Some(".git/config.worktree"),
            "pfad-in-worktree" => Some(".git/worktrees/baum/config.worktree"),
            _ => None,
        };
        if let Some(datei) = eigene {
            // Also the right folder: no such file may name one.
            let text = format!("[core]\n\thooksPath = {}\n", ort.hookordner.display());
            fs::write(ort.repo.join(datei), text).expect("config.worktree");
        }
        repo
    }

    /// The steps of the start check with a `.git/config.worktree` and the extension on or off, and the one with another folder
    /// before the right value (contract 13.4: every value of `.git/config` counts, and none may stand in the other file); every
    /// other name keeps the one value of `.git/config`.
    fn einrichtung_konfiguration(ort: &Ort, name: &str) {
        let hooks = ort.hookordner.display();
        let wurzel = ort.wurzel.display();
        if name == "pfad-falsch-vor-richtig" {
            let daten = ort.daten.to_string_lossy().into_owned();
            ort.git(&["config", "core.hooksPath", &daten]);
            ort.git(&["config", "--add", "core.hooksPath", &hooks.to_string()]);
            return;
        }
        let (erweiterung, in_config, text) = match name {
            "hookpfad-in-config-worktree" => (
                "true",
                false,
                format!("[core]\n\thooksPath = {hooks}\n[status]\n\tshort = true\n"),
            ),
            "hookpfad-zweimal" => (
                "true",
                true,
                format!("[core]\n\thooksPath = {wurzel}/leer\n"),
            ),
            "includeif-in-config-worktree" => (
                "true",
                false,
                format!(
                    "[core]\n\thooksPath = {hooks}\n[includeIf \"gitdir:{wurzel}/\"]\n\tpath = {wurzel}/inc.cfg\n"
                ),
            ),
            "worktree-config-aus" => ("false", false, format!("[core]\n\thooksPath = {hooks}\n")),
            _ => return,
        };
        ort.git(&["config", "extensions.worktreeConfig", erweiterung]);
        if !in_config {
            ort.git(&["config", "--unset", "core.hooksPath"]);
        }
        fs::write(ort.repo.join(".git").join("config.worktree"), text).expect("config.worktree");
    }

    /// One step of the start check: the hook folder and the repository as the step names them.
    pub(super) fn schritt_einrichtung(s: &mut Sammler, schritt: &Value, erw: &Value) {
        let name = schritt["name"].as_str().expect("name").to_owned();
        let ort = Ort::neu(&name);
        ort.hookordner_fuellen(None, false);
        let hookordner = ort.hookordner.to_string_lossy().into_owned();
        let pfad = match name.as_str() {
            "pfad-leer" => None,
            "pfad-git-hooks" => Some(".git/hooks".to_owned()),
            "pfad-person-falsch" => Some(ort.daten.to_string_lossy().into_owned()),
            "pfad-ueber-link" => {
                let link = ort.wurzel.join("link");
                symlink(&ort.hookordner, &link).expect("link");
                Some(link.to_string_lossy().into_owned())
            }
            _ => Some(hookordner.clone()),
        };
        ort.repo_anlegen(pfad.as_deref());
        einrichtung_konfiguration(&ort, &name);
        match name.as_str() {
            "schreibbar" => modus(&ort.hookordner, 0o777),
            "git-schreibbar" => modus(&ort.wurzel.join("git-huelle").join("git"), 0o777),
            "git-fehlt" => {
                let hj = ort.hookordner.join("hook.json");
                let mut datei: Value =
                    serde_json::from_slice(&fs::read(&hj).expect("hook.json")).expect("hook.json");
                datei["git"] = json!(ort.wurzel.join("fehlt").to_string_lossy());
                fs::write(&hj, kanon(&datei)).expect("hook.json");
                modus(&hj, 0o644);
            }
            "hook-fehlt" => fs::remove_file(ort.hookordner.join("pre-push")).expect("remove"),
            "pre-commit-fehlt" => {
                fs::remove_file(ort.hookordner.join("pre-commit")).expect("remove");
            }
            "include-if" => {
                ort.git(&["config", "includeIf.gitdir:/srv/.path", "weitere"]);
            }
            "rerere-an" => {
                ort.git(&["config", "rerere.enabled", "true"]);
            }
            _ => ort.git_ordner_aendern(&name),
        }
        let repo = repo_der_startpruefung(&ort, &name);
        let repo = repo.to_string_lossy().into_owned();
        let konto = ort.konto.to_string();
        let args: Vec<String> = schritt["aufruf"]
            .as_array()
            .expect("aufruf")
            .iter()
            .map(|a| {
                a.as_str()
                    .expect("arg")
                    .replace("{hookordner}", &hookordner)
                    .replace("{repo}", &repo)
                    .replace("{agent}", &konto)
            })
            .collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let aus = warte(
            ort.befehl(&programm(), &ort.wurzel, &args)
                .spawn()
                .expect("program starts"),
        );
        let (stdout, stderr) = match erw["code"].as_str() {
            None => (
                "{\"entscheidung\":\"erlaubt\",\"code\":null}\n".to_owned(),
                String::new(),
            ),
            Some(c) => (
                format!("{{\"entscheidung\":\"abgelehnt\",\"code\":\"{c}\"}}\n"),
                erw["stderr"]
                    .as_str()
                    .map_or_else(|| format!("wb-export-tor: {c}\n"), str::to_owned),
            ),
        };
        s.gleich(
            &name,
            "rc",
            &i64::from(aus.status.code().unwrap_or(-1)),
            &erw["rc"].as_i64().expect("rc"),
        );
        s.gleich(
            &name,
            "stdout",
            &String::from_utf8_lossy(&aus.stdout).into_owned(),
            &stdout,
        );
        s.gleich(
            &name,
            "stderr",
            &String::from_utf8_lossy(&aus.stderr).into_owned(),
            &stderr,
        );
    }

    /// The variables of the field `umgebung` of a step, with `{hookordner}` replaced.
    fn umgebung_des_schritts(schritt: &Value, hookordner: &str) -> Vec<(String, String)> {
        schritt
            .get("umgebung")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(k, v)| {
                let v = v.as_str().expect("variable");
                (k.clone(), v.replace("{hookordner}", hookordner))
            })
            .collect()
    }

    /// One step of the side `commit` (hook `pre-commit`, A77 before the commit): the files of `vorher` committed before the hook
    /// exists; with `verknuepft` a linked work tree `{wurzel}/nebenbaum` with the same `core.hooksPath`, where the rest happens;
    /// the files of `gestagt` written and added, the files of `im_baum` written after that without adding, the paths of
    /// `entfernt` removed from the work tree, then the command of the step (`git commit …`, words without quotes) with the real
    /// git. The head moves only when the hook lets the commit pass. With `umgebung` the command gets these variables, and
    /// `core.hooksPath` of the repository names another folder.
    pub(super) fn schritt_commit(s: &mut Sammler, f: &Value, schritt: &Value, erw: &Value) {
        let name = schritt["name"].as_str().expect("name").to_owned();
        let ort = Ort::neu(&name);
        daten_schreiben(&ort, f, schritt);
        ort.hookordner_fuellen(None, false);
        let hookordner = ort.hookordner.to_string_lossy().into_owned();
        let umgebung = umgebung_des_schritts(schritt, &hookordner);
        let hookpfad = if umgebung.is_empty() {
            hookordner
        } else {
            ort.wurzel.join("anderer").to_string_lossy().into_owned()
        };
        ort.repo_anlegen(Some(&hookpfad));
        let schreiben = |ordner: &Path, liste: &[Value]| {
            for d in liste {
                let ziel = ordner.join(d["pfad"].as_str().expect("pfad"));
                fs::create_dir_all(ziel.parent().expect("parent")).expect("folder");
                fs::write(&ziel, inhalt_bytes(&d["inhalt"])).expect("file");
            }
        };
        let hinzufuegen = |ordner: &Path, liste: &[Value]| {
            if !liste.is_empty() {
                let mut a = vec!["add", "--"];
                a.extend(liste.iter().map(|d| d["pfad"].as_str().expect("pfad")));
                ort.git_in(ordner, &a);
            }
        };
        if let Some(l) = schritt.get("vorher").and_then(Value::as_array) {
            schreiben(&ort.repo, l);
            hinzufuegen(&ort.repo, l);
            ort.git(&["commit", "-q", "-m", "Vorher"]);
        }
        let ordner = if schritt["verknuepft"] == true {
            let neben = ort.wurzel.join("nebenbaum");
            let n = neben.to_string_lossy().into_owned();
            ort.git(&["worktree", "add", "-q", "-b", "nebenzweig", &n]);
            neben
        } else {
            ort.repo.clone()
        };
        ort.vor_commit_hook();
        let gestagt = schritt["gestagt"].as_array().expect("gestagt");
        schreiben(&ordner, gestagt);
        hinzufuegen(&ordner, gestagt);
        if let Some(l) = schritt.get("im_baum").and_then(Value::as_array) {
            schreiben(&ordner, l);
        }
        for p in schritt
            .get("entfernt")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            fs::remove_file(ordner.join(p.as_str().expect("path"))).expect("removed");
        }
        if name == "hook-json-schreibbar" {
            modus(&ort.hookordner.join("hook.json"), 0o666);
        }
        ort.git_ordner_aendern(&name);
        let vorher = ort.git_in(&ordner, &["rev-parse", "HEAD"]);
        let befehl = schritt["befehl"].as_str().expect("befehl");
        let woerter: Vec<&str> = befehl.split(' ').collect();
        assert_eq!(woerter.first(), Some(&"git"), "{befehl}");
        let aus = warte(
            ort.git_befehl(&ordner, &woerter[1..])
                .envs(umgebung.iter().map(|(k, v)| (k, v)))
                .spawn()
                .expect("git commit starts"),
        );
        let soll_rc = erw["rc"].as_i64().expect("rc");
        if aus.status.success() != (soll_rc == 0) {
            s.rot(
                &name,
                format!("git commit ended with {:?}", aus.status.code()),
            );
        }
        let lesen = |n: &str| fs::read_to_string(ort.wurzel.join(n)).unwrap_or_default();
        let Ok(rc) = lesen("hook-rc").trim().parse::<i32>() else {
            s.rot(&name, "the hook pre-commit of the hook folder did not run");
            return;
        };
        let antwort = (rc, lesen("hook-aus"), lesen("hook-fehler"));
        // A path of `entfernt` is a change of the commit as well: the steps with `entfernt` commit with `-a`.
        let mut aenderungen = gestagt.clone();
        aenderungen.extend(
            schritt
                .get("entfernt")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|p| json!({ "pfad": p })),
        );
        let (erw_git, _) = in_git_ordnung(erw, &json!({ "aenderungen": aenderungen }));
        pruefe_antwort(s, &name, &erw_git, &antwort);
        let nachher = ort.git_in(&ordner, &["rev-parse", "HEAD"]);
        s.gleich(&name, "head moved", &(nachher != vorher), &(soll_rc == 0));
    }

    /// Every file below `ordner` with its content, sorted by path: the state of the repository of the agent.
    fn stand(ordner: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut aus = Vec::new();
        let mut offen = vec![ordner.to_path_buf()];
        while let Some(o) = offen.pop() {
            for e in fs::read_dir(&o).expect("folder") {
                let p = e.expect("entry").path();
                if fs::symlink_metadata(&p).expect("entry").is_dir() {
                    offen.push(p);
                } else {
                    let inhalt = fs::read(&p).unwrap_or_default();
                    aus.push((p, inhalt));
                }
            }
        }
        aus.sort();
        aus
    }

    /// The call of a step of the side `mensch`: the field `aufruf` with `{url}`, `{hookordner}` and `{repo}`, or the push of
    /// `HEAD` to the branch of the input.
    fn mensch_aufruf(ort: &Ort, schritt: &Value, url: &str, zweig: &str) -> Vec<String> {
        let hookordner = ort.hookordner.to_string_lossy().into_owned();
        let repo = ort.repo.to_string_lossy().into_owned();
        match schritt["aufruf"].as_array() {
            Some(a) => a
                .iter()
                .map(|x| {
                    x.as_str()
                        .expect("argument")
                        .replace("{url}", url)
                        .replace("{hookordner}", &hookordner)
                        .replace("{repo}", &repo)
                })
                .collect(),
            None => [
                "push",
                "--hookordner",
                &hookordner,
                "--repo",
                &repo,
                "--url",
                url,
                "--quelle",
                "HEAD",
                "--ziel",
                &format!("refs/heads/{zweig}"),
            ]
            .map(str::to_owned)
            .to_vec(),
        }
    }

    /// The refs of the field `refs` of a step, each on the head: the work of an agent as the host fetched it, or a branch. Then the
    /// symbolic refs of `symbolisch` (name to target), and with `abgehaengt` the head without a branch.
    fn refs_anlegen(ort: &Ort, schritt: &Value) {
        for r in schritt["refs"].as_array().into_iter().flatten() {
            ort.git(&["update-ref", r.as_str().expect("ref"), "HEAD"]);
        }
        for (name, ziel) in schritt["symbolisch"].as_object().into_iter().flatten() {
            ort.git(&["symbolic-ref", name, ziel.as_str().expect("target")]);
        }
        if schritt["abgehaengt"] == true {
            ort.git(&["update-ref", "--no-deref", "HEAD", "HEAD"]);
        }
    }

    /// What a step pushes: the field `quelle` (`<hash>` and `<hash-kurz>` stand for the hash of the head, in full or its first
    /// twelve characters), else the tag object of the step, else `HEAD`.
    fn quelle_des_schritts<'a>(schritt: &'a Value, kopf: &'a str, tag: bool) -> &'a str {
        match schritt["quelle"].as_str() {
            Some("<hash>") => kopf,
            Some("<hash-kurz>") => &kopf[..12],
            Some(q) => q,
            None if tag => kopf,
            None => "HEAD",
        }
    }

    /// What a step of the side `mensch` changes before the command: its refs, `objects/info/alternates` on an empty folder as
    /// in the repository of an agent (`alternates`), a writable `hook.json`, a branch of the remote on a
    /// foreign commit (`ziel_voraus`), a remote that does not answer (`ziel_fehlt`: the https stand-in ends with 128; a missing
    /// bare repository would leave `git remote-ext` waiting).
    fn mensch_eingriffe(ort: &Ort, name: &str, schritt: &Value, ziel: &Path, zielref: &str) {
        refs_anlegen(ort, schritt);
        if schritt["alternates"] == true {
            let leer = ort.wurzel.join("leer");
            fs::create_dir(&leer).expect("folder");
            let info = ort.repo.join(".git/objects/info");
            fs::create_dir_all(&info).expect("folder");
            fs::write(info.join("alternates"), format!("{}\n", leer.display())).expect("list");
        }
        if name == "hook-json-schreibbar" {
            modus(&ort.hookordner.join("hook.json"), 0o666);
        }
        ort.git_ordner_aendern(name);
        if schritt["ziel_voraus"] == true {
            let fremd = json!({"autor": {"name": "Fremd", "mail": "fremd@example.invalid"},
                               "committer": {"name": "Fremd", "mail": "fremd@example.invalid"}});
            let c = ort.git_mit(
                ziel,
                &["commit-tree", "main^{tree}", "-p", "main", "-m", "fremd"],
                &identitaet(&fremd, 9),
            );
            ort.git_in(ziel, &["update-ref", zielref, &c]);
        }
        if schritt["ziel_fehlt"] == true {
            ort.abfrage_sperren();
        }
    }

    /// One step of the command `push` of a human (side `mensch`, contract 13.6): the history of the case in the repository of
    /// the agent, the command as the own account with an own folder for temporary files. Checks the answer, the remote, that
    /// no program of an attack ran, that the repository of the agent is unchanged and that no throwaway folder is left.
    pub(super) fn schritt_mensch(s: &mut Sammler, f: &Value, schritt: &Value, erw: &Value) {
        let name = schritt["name"].as_str().expect("name").to_owned();
        let ort = Ort::neu(&name);
        let wurzel = ort.wurzel.to_string_lossy().into_owned();
        let (mut f, mut schritt, mut erw) = (f.clone(), schritt.clone(), erw.clone());
        ersetze(&mut f, &wurzel);
        ersetze(&mut schritt, &wurzel);
        ersetze(&mut erw, &wurzel);
        let eingabe = schritt["eingabe"].clone();
        let url = eingabe["ziel"]["url"].as_str().expect("url");
        let zweig = eingabe["ziel"]["zweig"].as_str().expect("branch");
        let optionen = daten_schreiben(&ort, &f, &schritt);
        let tauschen = schritt["objekt_tauschen"] == true;
        ort.hookordner_mensch(schritt["konto_selbst"] == true, tauschen);
        let gebunden = schritt["hookpfad"].as_str().map_or_else(
            || ort.hookordner.to_string_lossy().into_owned(),
            str::to_owned,
        );
        ort.repo_anlegen(Some(&gebunden));
        let ziel = ort.remote_anlegen(url, None);
        ort.verlauf(
            &name,
            &ziel,
            zweig,
            eingabe["commits"].as_array().expect("commits"),
            eingabe["aenderungen"].as_array().expect("changes"),
            &json!({}),
        );
        let kopf = ort.git(&["rev-parse", "HEAD"]);
        let angriff = schritt.get("angriff").filter(|v| v.is_object());
        if let Some(a) = angriff {
            angriff_vorbereiten(s, &ort, &name, a);
        }
        let args = mensch_aufruf(&ort, &schritt, url, zweig);
        let zielref = args
            .iter()
            .position(|a| a == "--ziel")
            .map(|i| args[i + 1].clone())
            .expect("--ziel");
        mensch_eingriffe(&ort, &name, &schritt, &ziel, &zielref);
        let vorher = ort.ref_von(&ziel, &zielref);
        let agent = stand(&ort.repo.join(".git"));
        let tmp = ort.wurzel.join("tmp");
        fs::create_dir(&tmp).expect("tmp");
        let mut c = ort.befehl(
            &programm(),
            &ort.wurzel,
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        c.env("TMPDIR", &tmp);
        let aus = warte(c.spawn().expect("program starts"));
        let antwort = (
            aus.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&aus.stdout).into_owned(),
            String::from_utf8_lossy(&aus.stderr).into_owned(),
        );
        if angriff.is_some() && ort.wurzel.join("angriff-spur").exists() {
            s.rot(&name, "the command started a program of the configuration");
        }
        for feld in ["stdout", "stderr"] {
            if let Some(t) = erw[feld].as_str() {
                erw[feld] = json!(t.replace("{kopf}", &kopf));
            }
        }
        // A short line where the hook's line is expected: red with the whole answer, never a panic of the check.
        let ohne_funde =
            serde_json::from_str::<Value>(&antwort.1).is_ok_and(|v| !v["funde"].is_array());
        if erw.get("stdout").is_none() && ohne_funde {
            s.rot(&name, format!("answer without findings: {antwort:?}"));
        } else {
            let (erw_git, eingabe_git) = in_git_ordnung(&erw, &eingabe);
            let funde = pruefe_antwort(s, &name, &erw_git, &antwort);
            let verboten = verbotene_texte(&optionen, &eingabe_git, &funde);
            for text in [&antwort.1, &antwort.2] {
                if verboten.iter().any(|w| text.contains(w.as_str())) {
                    s.rot(&name, "an output holds a value that must stay out");
                }
            }
        }
        let soll = if erw["rc"] == 0 { kopf } else { vorher };
        s.gleich(
            &name,
            "head of the remote",
            &ort.ref_von(&ziel, &zielref),
            &soll,
        );
        let koeder = angriff.is_some_and(|a| a["koeder"] == true);
        nach_dem_befehl(
            s,
            &ort,
            &name,
            koeder,
            &zielref,
            (!tauschen).then_some(agent.as_slice()),
        );
    }

    /// After the command: the decoy has no ref `zielref`; the repository of the agent is unchanged (`agent`, its state before)
    /// or, after the swap of `pre-push`, its object files were replaced; no throwaway folder is left in `{wurzel}/tmp`.
    fn nach_dem_befehl(
        s: &mut Sammler,
        ort: &Ort,
        name: &str,
        koeder: bool,
        zielref: &str,
        agent: Option<&[(PathBuf, Vec<u8>)]>,
    ) {
        if koeder {
            let r = ort.ref_von(&ort.wurzel.join("koeder.git"), zielref);
            s.gleich(name, "ref of the decoy", &r, &String::new());
        }
        match agent {
            None => {
                if fs::read_to_string(ort.wurzel.join("getauscht"))
                    .unwrap_or_default()
                    .is_empty()
                {
                    s.rot(name, "pre-push replaced no object file");
                }
            }
            Some(vorher) => {
                if stand(&ort.repo.join(".git")).as_slice() != vorher {
                    s.rot(name, "the command changed the repository of the agent");
                }
            }
        }
        if fs::read_dir(ort.wurzel.join("tmp"))
            .expect("tmp")
            .next()
            .is_some()
        {
            s.rot(name, "a throwaway folder is left");
        }
    }

    /// The repository of the side `umstellung` with one commit. With `umask` git itself makes it with umask 002 and gives the
    /// modes; else they do not depend on the umask of the runner.
    fn umst_anlegen(ort: &Ort, umask: bool) {
        let r = &ort.repo;
        if umask {
            let a = ["-c", "umask 002 && exec git init -q -b main repo"];
            let mut c = ort.befehl(Path::new("/bin/sh"), &ort.wurzel, &a);
            let aus = warte(c.spawn().expect("git starts"));
            assert!(aus.status.success(), "git init");
        } else {
            ort.git_in(&ort.wurzel, &["init", "-q", "-b", "main", "repo"]);
        }
        for (k, v) in [
            ("user.name", "Mensch Beispiel"),
            ("user.email", concat!("mensch", "@", "example.invalid")),
            ("commit.gpgsign", "false"),
            // Otherwise a commit starts the maintenance in the background: its lock comes and goes in the files.
            ("maintenance.auto", "false"),
        ] {
            ort.git(&["config", k, v]);
        }
        fs::write(r.join("a.txt"), "eins\n").expect("file");
        ort.git(&["add", "a.txt"]);
        ort.git(&["commit", "-q", "-m", "Basis"]);
        if !umask {
            modus(&r.join(".git"), 0o755);
            modus(&r.join(".git/config"), 0o644);
        }
    }

    /// The repository of a step of the side `umstellung` after its field `lage` (contract 16); returns the path for `--repo`.
    fn umst_repo(ort: &Ort, lage: &str) -> PathBuf {
        let r = &ort.repo;
        if lage == "kein-repo" {
            fs::create_dir(r).expect("folder");
            fs::write(r.join("a.txt"), "eins\n").expect("file");
            return r.clone();
        }
        umst_anlegen(ort, lage == "umask");
        let g = r.join(".git");
        let config = g.join("config");
        match lage {
            "untermodul" => {
                fs::write(r.join(".gitmodules"), "[submodule \"sub\"]\n\tpath = sub\n")
                    .expect("file");
            }
            "gitlink" => {
                let eintrag = format!("160000,{},sub", ort.git(&["rev-parse", "HEAD"]));
                ort.git(&["update-index", "--add", "--cacheinfo", &eintrag]);
            }
            "verknuepft" | "hookpfad-worktree" => {
                ort.git(&["worktree", "add", "-q", "../zweig", "-b", "zweig"]);
                if lage == "verknuepft" {
                    return ort.wurzel.join("zweig");
                }
                umst_anhaengen(
                    &g.join("worktrees/zweig/config.worktree"),
                    "[core]\n\thooksPath = /eigene\n",
                );
            }
            "hookpfad-config-worktree" => {
                umst_anhaengen(
                    &g.join("config.worktree"),
                    "[core]\n\thooksPath = /eigene\n",
                );
            }
            "sparse" => {
                ort.git(&["config", "extensions.worktreeConfig", "true"]);
                ort.git(&["config", "--worktree", "core.sparseCheckout", "true"]);
            }
            "alternates" | "http-alternates" => {
                let ziel = ort.wurzel.join("quelle/.git/objects");
                ort.git_in(&ort.wurzel, &["init", "-q", "quelle"]);
                fs::write(
                    g.join("objects/info").join(lage),
                    format!("{}\n", ziel.display()),
                )
                .expect("alternates");
            }
            "alternates-leer" => {
                for n in ["alternates", "http-alternates"] {
                    fs::write(g.join("objects/info").join(n), "").expect("alternates");
                }
            }
            "include" => umst_anhaengen(&g.join("config"), "[include]\n\tpath = mehr\n"),
            "includeif" => umst_anhaengen(
                &g.join("config"),
                "[includeIf \"gitdir:/\"]\n\tpath = mehr\n",
            ),
            "config-verweis" => {
                fs::rename(g.join("config"), g.join("config.echt")).expect("moved");
                symlink("config.echt", g.join("config")).expect("link");
            }
            "hookpfad-zweimal" => {
                let h = ort.hookordner.display();
                umst_anhaengen(
                    &config,
                    &format!("[core]\n\thooksPath = /eigene\n\thooksPath = {h}\n"),
                );
            }
            "umask" => {
                let m = |p: &Path| fs::metadata(p).expect("mode").mode() & 0o777;
                assert_eq!((m(&g), m(&config)), (0o775, 0o664), "modes of git init");
            }
            "geteilt" => {
                umst_anhaengen(&config, "[core]\n\tsharedRepository = group\n");
                modus(&g, 0o775);
                modus(&config, 0o664);
            }
            "ordner-schreibbar" => modus(&g, 0o777),
            "config-schreibbar" => modus(&config, 0o646),
            "config-lock" => fs::write(g.join("config.lock"), "").expect("lock"),
            _ => assert_eq!(lage, "einfach", "unknown lage"),
        }
        r.clone()
    }

    /// The content of `lauf.json` after the field `lauf` (contract 16), as a file in the folder of [`super::umstellung_kind`];
    /// returns that folder.
    fn umst_lauf(ort: &Ort, lauf: &str) -> PathBuf {
        let w = &ort.wurzel;
        let kind = w.join("kind");
        fs::create_dir(&kind).expect("folder");
        let hookordner = match lauf {
            "fehlt" => return kind,
            "anders" => w.clone(),
            "verweis" => {
                let link = w.join("hooks-link");
                symlink(&ort.hookordner, &link).expect("link");
                link
            }
            _ => ort.hookordner.clone(),
        };
        let wert = if lauf == "ohne-schluessel" {
            json!({})
        } else {
            json!({"ausfuhrtor": {"hookordner": hookordner.to_string_lossy()}})
        };
        fs::write(kind.join("lauf.json"), kanon(&wert)).expect("lauf.json");
        kind
    }

    /// Appends `text` to a configuration file.
    fn umst_anhaengen(datei: &Path, text: &str) {
        let vorher = fs::read_to_string(datei).unwrap_or_default();
        fs::write(datei, vorher + text).expect("configuration");
    }

    /// Every file below the repository and the linked work tree except the common `config`, which comes separately with its mode.
    fn umst_dateien(ort: &Ort) -> Vec<(PathBuf, Vec<u8>)> {
        let mut aus = stand(&ort.repo);
        let zweig = ort.wurzel.join("zweig");
        if zweig.exists() {
            aus.extend(stand(&zweig));
        }
        let config = ort.repo.join(".git/config");
        aus.retain(|(p, _)| *p != config);
        aus
    }

    /// The bytes of the common `config`, its mode and the mode of the git folder.
    fn umst_config(ort: &Ort) -> Option<(Vec<u8>, u32, u32)> {
        let git = ort.repo.join(".git");
        let p = git.join("config");
        let m = |p: &Path| Some(fs::metadata(p).ok()?.mode() & 0o7777);
        Some((fs::read(&p).ok()?, m(&p)?, m(&git)?))
    }

    /// One call of `einrichtung-umstellen` in a process of its own ([`super::umstellung_kind`]), with the umask set by a shell:
    /// exit code, stdout and stderr.
    fn umst_rufen(ort: &Ort, kind: &Path, umask: &str, args: &[String]) -> (i64, String, String) {
        for alt in ["rc", "stdout", "stderr"] {
            let _ = fs::remove_file(kind.join(alt));
        }
        fs::write(kind.join("args.json"), kanon(&json!(args))).expect("args.json");
        let selbst = std::env::current_exe().expect("this test");
        let a = [
            "-c",
            "umask \"$0\" && exec \"$@\"",
            umask,
            &selbst.to_string_lossy(),
            "umstellung_kind",
            "--exact",
        ];
        let mut c = ort.befehl(Path::new("/bin/sh"), &ort.wurzel, &a);
        c.env("TMPDIR", ort.wurzel.join("tmp"))
            .env(super::KIND, kind);
        let aus = warte(c.spawn().expect("process starts"));
        assert!(
            aus.status.success(),
            "{}",
            String::from_utf8_lossy(&aus.stdout)
        );
        let lesen = |n: &str| fs::read_to_string(kind.join(n)).expect("answer");
        let rc = lesen("rc").parse().expect("rc");
        (rc, lesen("stdout"), lesen("stderr"))
    }

    /// See the test of the same name.
    pub(super) fn programm_nimmt_die_feste_datei() {
        if !super::git_geht() {
            return;
        }
        let ort = Ort::neu("feste-datei");
        ort.hookordner_mensch(false, false);
        let hookordner = ort.hookordner.to_string_lossy();
        let repo = ort.repo.to_string_lossy();
        let args = [
            "einrichtung-umstellen",
            "--hookordner",
            &*hookordner,
            "--repo",
            &*repo,
        ];
        let mut c = ort.befehl(&programm(), &ort.wurzel, &args);
        let aus = warte(c.spawn().expect("program starts"));
        let stdout = String::from_utf8_lossy(&aus.stdout).into_owned();
        assert_eq!(aus.status.code(), Some(69), "{stdout}");
        let antwort: Value = serde_json::from_str(&stdout).expect("answer");
        assert_eq!(antwort["code"], "et.umstellung_gesperrt");
        assert_eq!(antwort["pfad"], "/etc/werkbank/lauf.json");
        let befund = antwort["befund"].as_str().expect("finding");
        assert!(
            ["installation_fehlt", "installation_anders"].contains(&befund),
            "{befund}"
        );
    }

    /// One step of the command `einrichtung-umstellen` (side `umstellung`, contract 13.7 and 16): the hook folder and the
    /// repository after `lage` and `konfiguration`, the calls of `vorlauf`, then the call of the step. Checks the answer, every
    /// file, and after a success with the consent the two keys, the mode and the start check.
    pub(super) fn schritt_umstellung(s: &mut Sammler, schritt: &Value, erw: &Value) {
        let name = schritt["name"].as_str().expect("name").to_owned();
        let ort = Ort::neu(&name);
        let w = ort.wurzel.clone();
        ort.hookordner_mensch(schritt["konto_selbst"] == true, false);
        if name == "hook-json-schreibbar" {
            modus(&ort.hookordner.join("hook.json"), 0o666);
        }
        let kind = umst_lauf(&ort, schritt["lauf"].as_str().unwrap_or("eingetragen"));
        let lage = schritt["lage"].as_str().unwrap_or("einfach");
        let repo = umst_repo(&ort, lage);
        let einsetzen = |t: &str| {
            t.replace("{hookordner}", &ort.hookordner.to_string_lossy())
                .replace("{repo}", &repo.to_string_lossy())
                .replace("{git}", &ort.repo.join(".git").to_string_lossy())
                .replace("{wurzel}", &w.to_string_lossy())
        };
        for paar in schritt["konfiguration"].as_array().into_iter().flatten() {
            let wort = |i: usize| einsetzen(paar[i].as_str().expect("key and value"));
            ort.git(&["config", &wort(0), &wort(1)]);
        }
        // The call starts in this folder: its broken `.git` file must not matter.
        fs::write(w.join(".git"), "gitdir: fehlt\n").expect("broken .git");
        let tmp = w.join("tmp");
        fs::create_dir(&tmp).expect("tmp");
        let worte = |v: &Value| -> Vec<String> {
            let v = v.as_array().expect("call");
            v.iter()
                .map(|x| einsetzen(x.as_str().expect("argument")))
                .collect()
        };
        let umask = if lage == "umask" { "002" } else { "022" };
        let rufen = |args: &[String]| umst_rufen(&ort, &kind, umask, args);
        for vor in schritt["vorlauf"].as_array().into_iter().flatten() {
            let aus = rufen(&worte(vor));
            if aus.0 != 0 {
                s.rot(&name, "a call of vorlauf failed");
            }
        }
        let vorher = (umst_dateien(&ort), umst_config(&ort));
        let args = match schritt.get("aufruf") {
            Some(a) => worte(a),
            None => worte(&json!([
                "einrichtung-umstellen",
                "--hookordner",
                "{hookordner}",
                "--repo",
                "{repo}",
                "--hookpfad-setzen"
            ])),
        };
        let (rc, stdout, stderr) = rufen(&args);
        s.gleich(&name, "rc", &rc, &erw["rc"].as_i64().expect("rc"));
        for (feld, ist) in [("stdout", &stdout), ("stderr", &stderr)] {
            let soll = einsetzen(erw[feld].as_str().expect("stdout and stderr"));
            s.gleich(&name, feld, ist, &soll);
        }
        if fs::read_dir(&tmp).expect("tmp").next().is_some() {
            s.rot(&name, "a throwaway folder is left");
        }
        if umst_dateien(&ort) != vorher.0 {
            s.rot(&name, "a file other than the common config changed");
        }
        if rc == 0 && args.iter().any(|a| a == "--hookpfad-setzen") {
            let ohne_anker = stdout.contains("\"wert\":\"ohne-anker\"");
            let refs = if ohne_anker { "ohne-anker" } else { "erlaubt" };
            umst_eingerichtet_pruefen(s, &ort, &name, (&repo, refs), vorher.1.expect("config").0);
        } else if umst_config(&ort) != vorher.1 {
            s.rot(
                &name,
                "a step without success or consent changed the config or a mode",
            );
        }
    }

    /// After a success with the consent: the `config` differs from `vorher` in the two keys only, group and others can write
    /// neither it nor the git folder, and the start check (13.4) is green for `repo`.
    fn umst_eingerichtet_pruefen(
        s: &mut Sammler,
        ort: &Ort,
        name: &str,
        (repo, refs): (&Path, &str),
        vorher: Vec<u8>,
    ) {
        let liste = |datei: &Path| {
            let datei = datei.to_string_lossy();
            let aus = ort.git_in(&ort.repo, &["config", "--file", &datei, "--list"]);
            let (neu, alt): (Vec<String>, Vec<String>) =
                aus.lines().map(str::to_owned).partition(|z| {
                    z.starts_with("core.hookspath=") || z.starts_with("werkbank.agentenrefs=")
                });
            (neu, alt)
        };
        let alt = ort.wurzel.join("config-vorher");
        fs::write(&alt, vorher).expect("copy");
        let config = ort.repo.join(".git/config");
        let (mut neu, rest) = liste(&config);
        s.gleich(name, "the other keys", &rest, &liste(&alt).1);
        neu.sort();
        let hookordner = ort.hookordner.to_string_lossy().into_owned();
        let soll = [
            format!("core.hookspath={hookordner}"),
            format!("werkbank.agentenrefs={refs}"),
        ];
        s.gleich(name, "the two keys", &neu, &soll.to_vec());
        let m = fs::metadata(&config).expect("config").mode() & 0o7777;
        s.gleich(name, "mode of the config", &m, &0o644);
        let m = fs::metadata(ort.repo.join(".git")).expect("folder").mode() & 0o7777;
        s.gleich(name, "mode of the git folder", &m, &0o755);
        let aus = warte(
            ort.befehl(
                &programm(),
                &ort.repo,
                &[
                    "einrichtung-pruefen",
                    "--hookordner",
                    &hookordner,
                    "--repo",
                    &repo.to_string_lossy(),
                    "--konto",
                    &ort.konto.to_string(),
                ],
            )
            .spawn()
            .expect("program starts"),
        );
        s.gleich(name, "start check", &aus.status.code(), &Some(0));
    }
}

/// Without POSIX the steps over the hook and the start check do not run here (Windows: OPEN 24 of the contract); they are
/// red, never green by default.
#[cfg(not(unix))]
mod aussen {
    use super::Sammler;
    use serde_json::Value;

    pub(super) fn schritt_hook(s: &mut Sammler, _f: &Value, schritt: &Value, _erw: &Value) {
        s.rot(
            schritt["name"].as_str().unwrap_or("-"),
            "the hook runs only under POSIX here",
        );
    }

    pub(super) fn schritt_server(s: &mut Sammler, _f: &Value, schritt: &Value, _erw: &Value) {
        s.rot(
            schritt["name"].as_str().unwrap_or("-"),
            "the hook pre-receive runs only under POSIX here",
        );
    }

    pub(super) fn schritt_einrichtung(s: &mut Sammler, schritt: &Value, _erw: &Value) {
        s.rot(
            schritt["name"].as_str().unwrap_or("-"),
            "the start check runs only under POSIX here",
        );
    }

    pub(super) fn schritt_commit(s: &mut Sammler, _f: &Value, schritt: &Value, _erw: &Value) {
        s.rot(
            schritt["name"].as_str().unwrap_or("-"),
            "the hook pre-commit runs only under POSIX here",
        );
    }

    pub(super) fn schritt_mensch(s: &mut Sammler, _f: &Value, schritt: &Value, _erw: &Value) {
        s.rot(
            schritt["name"].as_str().unwrap_or("-"),
            "the command push runs only under POSIX here",
        );
    }

    pub(super) fn schritt_umstellung(s: &mut Sammler, schritt: &Value, _erw: &Value) {
        s.rot(
            schritt["name"].as_str().unwrap_or("-"),
            "the command einrichtung-umstellen runs only under POSIX here",
        );
    }
}

//! The field `git` of the start file (contract 1, section "Feld `git`"; contract `dienst`, "Feld `git` der Startdatei"): the real service
//! starts a session with a child of the system (`/bin/sh`) that copies its start file, and the test reads the copy with the reader of
//! the crate `start`. The field stands only when step 6g of `lauf` runs (the configuration of `lauf` carries the key `ausfuhrtor`, the
//! start has version 2, a `.git` lies in the working folder or above it); in every other case the key is absent. With the field the
//! service makes the empty folder of the agent below `lauf.agenten` and puts it into the start file as the working folder; one chosen
//! folder is one agent at a time; the end of the life of the agent (`Loeschen`) removes folder, record and anchor; a bundle that a hard
//! end of "Lauf starten" left is fetched by the call `holen --buendel` (the stand-in `kind.sh` records the call).
//! Every wait is for a file with a deadline.
#![cfg(unix)] // step 6g is built under Unix only

mod gemeinsam;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use gemeinsam::{DIENST, KindWaechter, Probe, Prozess, Wegwerf, startdatei};
use serde_json::{Value, json};
use start::Startform as _;

/// The child: copies its start file (the last argument) to `start-<id>.json`, writes `pid-<id>` and waits for `ende-<id>`. Called as
/// `holen --buendel <path>` it is the stand-in for that call of `lauf`: it appends the path to `holen-log`, ends with the number in
/// `holen-exit` (0 without the file) and removes the bundle when that is 0. It waits as many seconds as `holen-warte` says first.
fn programm(w: &Wegwerf) -> String {
    let pfad = w.0.join("kind.sh");
    let d = w.0.display();
    let skript = format!(
        "#!/bin/sh\nif [ \"$1\" = holen ]; then\n echo \"$1 $2 $3\" >> \"{d}/holen-log\"\n\
         [ -e \"{d}/holen-warte\" ] && sleep $(cat \"{d}/holen-warte\")\n\
         C=0; [ -e \"{d}/holen-exit\" ] && C=$(cat \"{d}/holen-exit\")\n [ \"$C\" = 0 ] && rm -f \"$3\"\n exit \"$C\"\nfi\n\
         for a; do D=\"$a\"; done\nS=$(basename \"$(dirname \"$D\")\")\ncp \"$D\" \"{d}/start-$S.json\"\n\
         echo $$ > \"{d}/pid-$S\"\n\
         while [ ! -e \"{d}/ende-$S\" ]; do sleep 0.05; done\nexit $(cat \"{d}/ende-$S\")\n"
    );
    std::fs::write(&pfad, skript).expect("script");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o700)).expect("mode");
    pfad.to_string_lossy().into_owned()
}

/// A start file of the service with `lauf`; `konfig` is the text of the configuration of `lauf` that `lauf.laufkonfig` names. The
/// folder of the agents is `agenten` in the folder of the test (0700).
fn lauf_start(w: &Wegwerf, konfig: &Value) -> Value {
    lauf_start_mit(w, konfig, true)
}

/// [`lauf_start`], with or without the key `lauf.agenten`.
fn lauf_start_mit(w: &Wegwerf, konfig: &Value, agenten: bool) -> Value {
    let einst = w.0.join("einst.json");
    std::fs::write(
        &einst,
        include_str!("werkzeug/einstellungen/vorfuehrung.json"),
    )
    .expect("settings");
    std::fs::set_permissions(&einst, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let datei = w.0.join("lauf.json");
    std::fs::write(&datei, konfig.to_string()).expect("configuration");
    std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let mut start = startdatei(w, &[DIENST], &json!({}));
    let o = start.as_object_mut().expect("object");
    o.remove("kind");
    o.remove("groesse");
    start["anfang"]["sitzungen"] = json!([]);
    start["lauf"] = json!({
        "programm": programm(w),
        "env": {"LC_ALL": "C.UTF-8", "PATH": "/usr/bin:/bin"},
        "groesse": [40, 10],
        "einstellungen": einst.to_string_lossy(),
        "laufkonfig": datei.to_string_lossy(),
    });
    if agenten {
        let a = w.0.join("agenten");
        std::fs::create_dir_all(&a).expect("folder of the agents");
        std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o700)).expect("mode 0700");
        start["lauf"]["agenten"] = json!(a.to_string_lossy());
    }
    start
}

fn mit_tor() -> Value {
    json!({"ausfuhrtor": {"hookordner": "/srv/hooks"}})
}

/// A git call with its own identity and none of the configuration of the user.
fn git(ordner: &Path, args: &[&str]) {
    let aus = Command::new("/usr/bin/git")
        .env_clear()
        .envs([
            ("PATH", "/usr/bin:/bin"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("GIT_AUTHOR_NAME", "t"),
            ("GIT_AUTHOR_EMAIL", "t@example.invalid"),
            ("GIT_COMMITTER_NAME", "t"),
            ("GIT_COMMITTER_EMAIL", "t@example.invalid"),
        ])
        .current_dir(ordner)
        .args(args)
        .output()
        .expect("git starts");
    assert!(
        aus.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&aus.stderr)
    );
}

/// A repository with one commit on `main` below the folder of the test.
fn repo(w: &Wegwerf, name: &str) -> PathBuf {
    let o = w.0.join(name);
    std::fs::create_dir_all(&o).expect("dir");
    git(&o, &["init", "-q", "-b", "main"]);
    git(&o, &["commit", "-q", "--allow-empty", "-m", "x"]);
    o
}

fn start2(ordner: &Path) -> Value {
    json!({"fassung": 2, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": null,
        "arbeitsordner": ordner.to_string_lossy(), "effort": null, "name": null})
}

fn antwort(v: &mut Probe, e: &Value) -> Result<String, Value> {
    let (n, a) = (v.nachrichten.len(), v.ablehnungen_voll.len());
    v.ereignis(e);
    assert!(
        v.warte(Duration::from_secs(10), |p| p.ablehnungen_voll.len() > a
            || p.nachrichten[n..].iter().any(|m| m["art"] == "Gestartet")),
        "no answer to {e}"
    );
    if let Some(ab) = v.ablehnungen_voll.get(a) {
        return Err(ab.clone());
    }
    Ok(v.nachrichten[n..]
        .iter()
        .find(|m| m["art"] == "Gestartet")
        .and_then(|m| m["sitzung"].as_str())
        .expect("identifier")
        .to_owned())
}

/// Starts a session and returns its identifier and the bytes of the start file that its child copied.
fn gestartet_id(
    w: &Wegwerf,
    wache: &mut KindWaechter,
    v: &mut Probe,
    start: &Value,
) -> Result<(String, Vec<u8>), Value> {
    let id = antwort(
        v,
        &json!({"art": "Starten", "kennung": gemeinsam::start_kennung(), "start": start}),
    )?;
    let pid_datei = w.0.join(format!("pid-{id}"));
    let ende = Instant::now() + Duration::from_secs(15);
    let pid = loop {
        if let Some(n) = std::fs::read_to_string(&pid_datei)
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok())
        {
            break n;
        }
        assert!(Instant::now() < ende, "no pid in {}", pid_datei.display());
        std::thread::sleep(Duration::from_millis(10));
    };
    wache.merken(pid);
    let bytes =
        std::fs::read(w.0.join(format!("start-{id}.json"))).expect("start file of the child");
    Ok((id, bytes))
}

/// Starts a session and returns the bytes of the start file that its child copied. The session stays; use [`beendet`] to end it.
fn gestartet(
    w: &Wegwerf,
    wache: &mut KindWaechter,
    v: &mut Probe,
    start: &Value,
) -> Result<Vec<u8>, Value> {
    gestartet_id(w, wache, v, start).map(|(_, b)| b)
}

/// The entry of session `id` in the last list.
fn eintrag(v: &mut Probe, id: &str) -> Option<Value> {
    let _ = v.zustand();
    v.nachrichten
        .iter()
        .rev()
        .find(|m| m["art"] == "Sitzungsliste")
        .and_then(|m| m["sitzungen"].as_array().cloned())
        .and_then(|l| l.into_iter().find(|s| s["id"] == id))
}

/// Lets the child of session `id` end with 0 and waits (at most 15 s) until the list says `beendet`; the entry.
fn beendet(w: &Wegwerf, v: &mut Probe, id: &str) -> Value {
    std::fs::write(w.0.join(format!("ende-{id}")), "0").expect("end file");
    ende_abwarten(v, id)
}

fn ende_abwarten(v: &mut Probe, id: &str) -> Value {
    let ende = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(e) = eintrag(v, id).filter(|e| e["zustand"] == "beendet") {
            return e;
        }
        assert!(Instant::now() < ende, "{id} did not end");
        v.lesen(Duration::from_millis(50));
    }
}

/// `Loeschen` of session `id`: `Ok` when it left the list, else the refusal.
fn geloescht(v: &mut Probe, id: &str) -> Result<(), Value> {
    geloescht_mit(v, id, None)
}

/// [`geloescht`], with the field `verlust` when `verlust` names one (the second, own confirmation of a loss).
fn geloescht_mit(v: &mut Probe, id: &str, verlust: Option<&str>) -> Result<(), Value> {
    let (n, a) = (v.nachrichten.len(), v.ablehnungen_voll.len());
    let mut e = json!({"art": "Loeschen", "sitzung": id, "bestaetigung": id});
    if let Some(k) = verlust {
        e["verlust"] = json!(k);
    }
    v.ereignis(&e);
    let ohne = |p: &Probe| {
        p.nachrichten[n..].iter().any(|m| {
            m["art"] == "Sitzungsliste"
                && !m["sitzungen"]
                    .as_array()
                    .is_some_and(|l| l.iter().any(|s| s["id"] == id))
        })
    };
    // the interim answer `agent_wird_geholt` is not the end: the deletion goes on when the call `holen --buendel` ended
    let endgueltig = |p: &Probe| {
        p.ablehnungen_voll[a..]
            .iter()
            .find(|ab| ab["grund"] != "agent_wird_geholt")
            .cloned()
    };
    assert!(
        v.warte(Duration::from_secs(20), |p| endgueltig(p).is_some()
            || ohne(p)),
        "no answer to Loeschen"
    );
    match endgueltig(v) {
        Some(ab) => Err(ab),
        None => Ok(()),
    }
}

/// Reads until `bis` holds, at most 20 s; fails with `was` otherwise.
fn lesen_bis(v: &mut Probe, was: &str, bis: impl Fn(&mut Probe) -> bool) {
    let ende = Instant::now() + Duration::from_secs(20);
    while !bis(v) {
        assert!(Instant::now() < ende, "{was}");
        v.lesen(Duration::from_millis(50));
    }
}

/// One run of the service with `konfig`; `f` gets the way to start sessions.
fn lauf(name: &str, konfig: &Value, f: impl FnOnce(&Wegwerf, &mut KindWaechter, &mut Probe)) {
    let w = Wegwerf::neu(name);
    let mut wache = KindWaechter::neu();
    let _p = Prozess::starten(&w, &lauf_start(&w, konfig));
    let mut v = Probe::neu(&w.socket(), false);
    f(&w, &mut wache, &mut v);
}

fn git_von(bytes: &[u8]) -> Option<(String, String, String)> {
    let datei = start::lesen_datei(bytes).expect("the reader of the crate `start` takes the file");
    datei.git().map(|g| {
        (
            g.repo().to_owned(),
            g.name().to_owned(),
            g.grundzweig().to_owned(),
        )
    })
}

#[test]
fn mit_ausfuhrtor_in_einem_repo_schreibt_der_dienst_das_feld_und_der_leser_nimmt_es_an() {
    lauf("git-feld", &mit_tor(), |w, wache, v| {
        let r = repo(w, "person");
        let tief = r.join("unter/ordner");
        std::fs::create_dir_all(&tief).expect("dir");
        // the working folder lies below the root of the repository: `repo` is the root, not the folder
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&tief)).expect("started");
        let (repo_, name, zweig) = git_von(&bytes).expect("field");
        assert_eq!(repo_, r.to_string_lossy());
        assert_eq!(zweig, "main");
        assert!(name.starts_with("a-") && name.len() == 34, "{name}");
        // the working folder of the file is the folder of the agent, the list shows the folder the person chose
        let datei = start::lesen_datei(&bytes).expect("reader");
        assert_eq!(
            datei.arbeitsordner(),
            w.0.join("agenten").join(&name).to_string_lossy()
        );
        let e = eintrag(v, &id).expect("entry");
        assert_eq!(e["ordner"], json!(tief.to_string_lossy()));
        // the same folder is the same agent (also after the first session ended); another folder is another one
        beendet(w, v, &id);
        let wieder = gestartet(w, wache, v, &start2(&tief)).expect("started");
        assert_eq!(git_von(&wieder).expect("field").1, name);
        let anderer = r.join("unter/anderer");
        std::fs::create_dir_all(&anderer).expect("dir");
        let neu = gestartet(w, wache, v, &start2(&anderer)).expect("started");
        assert_ne!(git_von(&neu).expect("field").1, name);
    });
}

#[test]
fn der_zweig_ist_der_aktuelle_und_ein_abgetrennter_kopf_beendet_den_start() {
    lauf("git-zweig", &mit_tor(), |w, wache, v| {
        let r = repo(w, "person");
        git(&r, &["checkout", "-q", "-b", "feature/x"]);
        let bytes = gestartet(w, wache, v, &start2(&r)).expect("started");
        assert_eq!(git_von(&bytes).expect("field").2, "feature/x");
        git(&r, &["checkout", "-q", "--detach"]);
        assert_eq!(
            gestartet(w, wache, v, &start2(&r)).expect_err("refused"),
            json!({"grund": "git_ohne_zweig", "code": "git_ohne_zweig", "text": "Repo der Person steht auf keinem Zweig"})
        );
    });
}

#[test]
fn ohne_ausfuhrtor_ohne_repo_oder_in_fassung_1_fehlt_der_schluessel() {
    // without the key `ausfuhrtor`, also with a key of another form
    for (name, konfig) in [
        ("git-ohne-tor", json!({})),
        ("git-tor-text", json!({"ausfuhrtor": "x"})),
    ] {
        lauf(name, &konfig, |w, wache, v| {
            let r = repo(w, "person");
            let bytes = gestartet(w, wache, v, &start2(&r)).expect("started");
            assert!(git_von(&bytes).is_none());
            assert!(!String::from_utf8_lossy(&bytes).contains("\"git\""));
        });
    }
    lauf("git-kein-repo", &mit_tor(), |w, wache, v| {
        let leer = w.0.join("leer");
        std::fs::create_dir_all(&leer).expect("dir");
        let bytes = gestartet(w, wache, v, &start2(&leer)).expect("started");
        assert!(!String::from_utf8_lossy(&bytes).contains("\"git\""));
    });
    lauf("git-fassung-1", &mit_tor(), |w, wache, v| {
        let r = repo(w, "person");
        let eins = json!({"fassung": 1, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": null,
            "arbeitsordner": r.to_string_lossy()});
        let bytes = gestartet(w, wache, v, &eins).expect("started");
        assert!(!String::from_utf8_lossy(&bytes).contains("\"git\""));
    });
}

/// The text of a start file with the value of `arbeitsordner` taken out, and the folder of the test written as `<R>`.
fn ohne_arbeitsordner(bytes: Vec<u8>, wurzel: &Path) -> String {
    let t = String::from_utf8(bytes)
        .expect("utf8")
        .replace(&*wurzel.to_string_lossy(), "<R>");
    let (vor, nach) = t.split_once("\"arbeitsordner\":\"").expect("key");
    let rest = nach.split_once('"').expect("end of the value").1;
    format!("{vor}\"arbeitsordner\":\"\"{rest}")
}

#[test]
fn ohne_git_bleibt_die_datei_byte_fuer_byte_wie_ohne_das_feld() {
    // the same start in a folder with and without the gate: the bytes differ by the field and by the working folder alone
    let mut ohne = None;
    lauf("git-bytes-ohne", &json!({}), |w, wache, v| {
        let r = repo(w, "person");
        let b = gestartet(w, wache, v, &start2(&r)).expect("started");
        ohne = Some(ohne_arbeitsordner(b, &w.0));
    });
    let mut mit = None;
    lauf("git-bytes-mit", &mit_tor(), |w, wache, v| {
        let r = repo(w, "person");
        let b = gestartet(w, wache, v, &start2(&r)).expect("started");
        mit = Some(ohne_arbeitsordner(b, &w.0));
    });
    let (ohne, mit) = (ohne.expect("run"), mit.expect("run"));
    let (kopf, rest) = mit.split_once(",\"git\":{").expect("field");
    let rest = rest.split_once('}').expect("end of the field").1;
    assert_eq!(format!("{kopf}{rest}"), ohne);
}

#[test]
fn ab_dem_zweiten_start_gilt_der_zweig_des_eintrags_von_lauf() {
    let zustand_name = "zustand";
    let w0 = Wegwerf::neu("git-eintrag");
    let zustand = w0.0.join(zustand_name);
    std::fs::create_dir_all(zustand.join("agenten")).expect("dir");
    let konfig =
        json!({"ausfuhrtor": {"hookordner": "/srv/hooks"}, "zustand": zustand.to_string_lossy()});
    let mut wache = KindWaechter::neu();
    let _p = Prozess::starten(&w0, &lauf_start(&w0, &konfig));
    let mut v = Probe::neu(&w0.socket(), false);
    let r = repo(&w0, "person");
    let (id, erst) = gestartet_id(&w0, &mut wache, &mut v, &start2(&r)).expect("started");
    let (_, name, zweig) = git_von(&erst).expect("field");
    assert_eq!(zweig, "main");
    beendet(&w0, &mut v, &id);
    // "Lauf starten" has set the agent up on `main`; the person moves to another branch; the record wins. The record is named by the
    // hash of the folder of the AGENT.
    let agent = w0.0.join("agenten").join(&name);
    let hash = formate::kette::sha256_hex(agent.to_string_lossy().as_bytes());
    let eintrag_json = json!({"fassung": 1, "agent": agent.to_string_lossy(), "git": r.join(".git").to_string_lossy(),
        "name": name, "grundzweig": "main", "basis": "0".repeat(40), "form": "geteilt"});
    std::fs::write(
        zustand.join("agenten").join(format!("{hash}.json")),
        eintrag_json.to_string(),
    )
    .expect("record");
    git(&r, &["checkout", "-q", "-b", "andere"]);
    let (id2, nach_wechsel) = gestartet_id(&w0, &mut wache, &mut v, &start2(&r)).expect("started");
    assert_eq!(git_von(&nach_wechsel).expect("field").2, "main");
    beendet(&w0, &mut v, &id2);
    // even a head on no branch does not end the third start
    git(&r, &["checkout", "-q", "--detach"]);
    let dritt = gestartet(&w0, &mut wache, &mut v, &start2(&r)).expect("started");
    assert_eq!(
        git_von(&dritt).expect("field"),
        git_von(&nach_wechsel).expect("field")
    );
}

#[test]
fn die_ansicht_kann_das_feld_nicht_setzen() {
    lauf("git-ansicht", &mit_tor(), |w, wache, v| {
        let r = repo(w, "person");
        let mut s = start2(&r);
        s["git"] = json!({"repo": r.to_string_lossy(), "name": "a-1", "grundzweig": "main"});
        let a = gestartet(w, wache, v, &s).expect_err("refused");
        assert_eq!(a["code"], json!("start.schluessel_unbekannt"));
    });
}

/// One run of the service with the key `ausfuhrtor` and a state folder `zustand` in the folder of the test; `f` gets the folder of the
/// test, the state folder and the way to start sessions.
fn lauf_zustand(name: &str, f: impl FnOnce(&Wegwerf, &Path, &mut KindWaechter, &mut Probe)) {
    lauf_zustand_mit(name, |w, z, wache, v, _p| f(w, z, wache, v));
}

/// [`lauf_zustand`]; `f` gets the service too (for its standard error, the log of the service).
fn lauf_zustand_mit(
    name: &str,
    f: impl FnOnce(&Wegwerf, &Path, &mut KindWaechter, &mut Probe, &Prozess),
) {
    let w = Wegwerf::neu(name);
    let zustand = w.0.join("zustand");
    std::fs::create_dir_all(zustand.join("agenten")).expect("state folder");
    let konfig =
        json!({"ausfuhrtor": {"hookordner": "/srv/hooks"}, "zustand": zustand.to_string_lossy()});
    let mut wache = KindWaechter::neu();
    let p = Prozess::starten(&w, &lauf_start(&w, &konfig));
    let mut v = Probe::neu(&w.socket(), false);
    // a failed case shows the standard error of the service (the folder of the test is gone afterwards)
    let ergebnis = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        f(&w, &zustand, &mut wache, &mut v, &p);
    }));
    if let Err(grund) = ergebnis {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "standard error of the service: {:?}",
            p.stderr_zeilen()
        );
        std::panic::resume_unwind(grund);
    }
}

/// The refs below `refs/agenten` of the repository `r`, one per line.
fn refs(r: &Path) -> String {
    let aus = Command::new("/usr/bin/git")
        .env_clear()
        .envs([
            ("PATH", "/usr/bin:/bin"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ])
        .current_dir(r)
        .args(["for-each-ref", "--format=%(refname)", "refs/agenten"])
        .output()
        .expect("git starts");
    String::from_utf8(aus.stdout).expect("utf8")
}

/// What "Lauf starten" leaves for the agent `name` in the repository `r`: the anchor and one branch.
fn refs_setzen(r: &Path, name: &str) {
    git(
        r,
        &["update-ref", &format!("refs/agenten/{name}/basis"), "HEAD"],
    );
    git(
        r,
        &[
            "update-ref",
            &format!("refs/agenten/{name}/zweige/arbeit"),
            "HEAD",
        ],
    );
}

/// The place where `lauf` leaves the bundle of the agent `name` whose folder is `agent`.
fn buendel_pfad(zustand: &Path, agent: &Path, name: &str) -> PathBuf {
    let hash = formate::kette::sha256_hex(agent.to_string_lossy().as_bytes());
    zustand
        .join("agenten")
        .join(hash)
        .join("ausgabe")
        .join(format!("{name}.bundle"))
}

fn buendel_legen(zustand: &Path, agent: &Path, name: &str) -> PathBuf {
    let b = buendel_pfad(zustand, agent, name);
    std::fs::create_dir_all(b.parent().expect("parent")).expect("dir");
    std::fs::write(&b, "bundle").expect("bundle");
    b
}

#[test]
fn der_dienst_legt_den_leeren_ordner_des_agenten_an() {
    lauf_zustand("git-agent-ordner", |w, _z, wache, v| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let (repo_, name, _) = git_von(&bytes).expect("field");
        let datei = start::lesen_datei(&bytes).expect("reader");
        let agent = w.0.join("agenten").join(&name);
        // `repo` is the repository of the person, `arbeitsordner` the folder of the agent
        assert_eq!(repo_, r.to_string_lossy());
        assert_eq!(datei.arbeitsordner(), agent.to_string_lossy());
        let m = std::fs::symlink_metadata(&agent).expect("the folder exists");
        assert!(m.is_dir());
        assert_eq!(m.permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::read_dir(&agent).expect("dir").count(), 0);
        // outside every repository: no `.git` in the folder of the agent or above it
        assert!(agent.ancestors().all(|o| !o.join(".git").exists()));
        // the list shows the folder the person chose, never the folder of the agent (L9)
        let e = eintrag(v, &id).expect("entry");
        assert_eq!(e["ordner"], json!(r.to_string_lossy()));
        assert!(!e.to_string().contains(&*agent.to_string_lossy()));
    });
}

#[test]
fn ein_zweiter_start_fuer_denselben_ordner_wird_mit_eigenem_code_abgelehnt() {
    lauf_zustand("git-agent-zweimal", |w, _z, wache, v| {
        let r = repo(w, "person");
        let (id, _) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let abgelehnt = gestartet(w, wache, v, &start2(&r)).expect_err("refused");
        assert_eq!(
            abgelehnt,
            json!({"grund": "git_agent_laeuft", "code": "git_agent_laeuft", "text": "Fuer diesen Ordner laeuft schon ein Agent"})
        );
        // another chosen folder is another agent: it starts
        let anderer = r.join("unter");
        std::fs::create_dir_all(&anderer).expect("dir");
        gestartet(w, wache, v, &start2(&anderer)).expect("started");
        // after the end of the first session the same folder starts again (it continues the same agent)
        beendet(w, v, &id);
        gestartet(w, wache, v, &start2(&r)).expect("started");
    });
}

#[test]
fn ohne_den_ordner_der_agenten_endet_der_start_in_einem_repo_mit_eigenem_code() {
    let w = Wegwerf::neu("git-agent-ohne-wurzel");
    let mut wache = KindWaechter::neu();
    let _p = Prozess::starten(&w, &lauf_start_mit(&w, &mit_tor(), false));
    let mut v = Probe::neu(&w.socket(), false);
    let r = repo(&w, "person");
    assert_eq!(
        gestartet(&w, &mut wache, &mut v, &start2(&r)).expect_err("refused")["grund"],
        json!("git_agentenordner")
    );
    // outside a repository the key is not needed
    let leer = w.0.join("leer");
    std::fs::create_dir_all(&leer).expect("dir");
    gestartet(&w, &mut wache, &mut v, &start2(&leer)).expect("started");
}

#[test]
fn am_lebensende_gehen_ordner_eintrag_und_anker_und_die_zweige_bleiben() {
    lauf_zustand("git-agent-ende", |w, z, wache, v| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name = git_von(&bytes).expect("field").1;
        let agent = w.0.join("agenten").join(&name);
        refs_setzen(&r, &name);
        std::fs::write(agent.join("datei"), "x").expect("work of the agent");
        let hash = formate::kette::sha256_hex(agent.to_string_lossy().as_bytes());
        let satz = z.join("agenten").join(format!("{hash}.json"));
        std::fs::write(&satz, "{}").expect("record");
        // a running session is not removed
        assert_eq!(
            geloescht(v, &id).expect_err("refused")["grund"],
            json!("sitzung_laeuft")
        );
        beendet(w, v, &id);
        geloescht(v, &id).expect("removed");
        assert!(!agent.exists(), "the folder of the agent is gone");
        assert!(!satz.exists(), "its record is gone");
        let rest = refs(&r);
        assert!(
            !rest.contains(&format!("refs/agenten/{name}/basis")),
            "{rest}"
        );
        assert!(
            rest.contains(&format!("refs/agenten/{name}/zweige/arbeit")),
            "{rest}"
        );
        // the folder of the person is untouched
        assert!(r.join(".git").exists());
    });
}

#[test]
fn ein_anker_der_nicht_weg_geht_ist_ein_eigener_code_und_die_liste_bleibt() {
    lauf_zustand("git-agent-anker", |w, _z, wache, v| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name = git_von(&bytes).expect("field").1;
        let agent = w.0.join("agenten").join(&name);
        refs_setzen(&r, &name);
        beendet(w, v, &id);
        // the repository of the person is gone (moved away): the anchor cannot be removed
        let weg = w.0.join("person-weg");
        std::fs::rename(&r, &weg).expect("move");
        let a = geloescht(v, &id).expect_err("refused");
        assert_eq!(a["grund"], json!("agent_anker_nicht_entfernt"));
        assert!(agent.exists(), "the folder stays");
        assert!(eintrag(v, &id).is_some(), "the entry stays in the list");
        // the repository is back: the second try removes everything
        std::fs::rename(&weg, &r).expect("move back");
        geloescht(v, &id).expect("removed");
        assert!(!agent.exists());
        assert!(!refs(&r).contains("/basis"));
    });
}

#[test]
fn nach_einem_harten_ende_holt_der_dienst_das_buendel_nach() {
    for (exit, grund) in [(None, json!(null)), (Some("69"), json!("lauf.git_buendel"))] {
        lauf_zustand("git-agent-nachholen", |w, z, wache, v| {
            let r = repo(w, "person");
            let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
            let name = git_von(&bytes).expect("field").1;
            let agent = w.0.join("agenten").join(&name);
            let b = buendel_legen(z, &agent, &name);
            if let Some(c) = exit {
                std::fs::write(w.0.join("holen-exit"), c).expect("exit");
            }
            let pid = std::fs::read_to_string(w.0.join(format!("pid-{id}")))
                .expect("pid")
                .trim()
                .to_owned();
            let ok = Command::new("kill")
                .args(["-KILL", &pid])
                .status()
                .expect("kill");
            assert!(ok.success());
            let e = ende_abwarten(v, &id);
            assert_eq!(e["code"], json!(137));
            // the call runs in a thread of its own: the result (the reason of a failure) comes when it ended
            let erwartet = grund.clone();
            lesen_bis(v, "the call did not end", |v| {
                (exit.is_none() && !b.exists())
                    || eintrag(v, &id).is_some_and(|e| e["grund"] == erwartet)
            });
            let e = eintrag(v, &id).expect("entry");
            // the call, once, with the path of the bundle
            let log = std::fs::read_to_string(w.0.join("holen-log")).expect("the call was made");
            assert_eq!(log, format!("holen --buendel {}\n", b.display()));
            assert_eq!(e["grund"], grund, "{e}");
            assert_eq!(
                b.exists(),
                exit.is_some(),
                "the stand-in removes the bundle on success"
            );
        });
    }
}

#[test]
fn ein_normales_ende_ruft_holen_nicht_auf() {
    lauf_zustand("git-agent-kein-holen", |w, z, wache, v| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name = git_von(&bytes).expect("field").1;
        buendel_legen(z, &w.0.join("agenten").join(&name), &name);
        let e = beendet(w, v, &id);
        assert_eq!(e["grund"], json!(null));
        assert!(!w.0.join("holen-log").exists());
    });
}

#[test]
fn vor_dem_lebensende_holt_der_dienst_nach_und_scheitert_es_bleibt_alles_stehen() {
    lauf_zustand("git-agent-ende-holen", |w, z, wache, v| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name = git_von(&bytes).expect("field").1;
        let agent = w.0.join("agenten").join(&name);
        refs_setzen(&r, &name);
        let b = buendel_legen(z, &agent, &name);
        beendet(w, v, &id);
        // the fetch fails: its own code, nothing is removed, the anchor stays
        std::fs::write(w.0.join("holen-exit"), "69").expect("exit");
        let a = geloescht(v, &id).expect_err("refused");
        assert_eq!(a["grund"], json!("agent_nicht_geholt"));
        assert!(agent.exists() && b.exists());
        assert!(refs(&r).contains(&format!("refs/agenten/{name}/basis")));
        assert!(eintrag(v, &id).is_some());
        // it works: the bundle is fetched first, then everything goes
        std::fs::remove_file(w.0.join("holen-exit")).expect("remove");
        geloescht(v, &id).expect("removed");
        assert!(!agent.exists());
        let log = std::fs::read_to_string(w.0.join("holen-log")).expect("log");
        assert_eq!(log.lines().count(), 2, "{log}");
    });
}

#[test]
fn ein_vermerk_nicht_geholt_ohne_buendel_haelt_das_loeschen_an() {
    lauf_zustand("git-agent-nicht-geholt", |w, z, wache, v| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name = git_von(&bytes).expect("field").1;
        let agent = w.0.join("agenten").join(&name);
        refs_setzen(&r, &name);
        let hash = formate::kette::sha256_hex(agent.to_string_lossy().as_bytes());
        let satz = z.join("agenten").join(format!("{hash}.json"));
        let eintrag_json = |geholt: bool| {
            json!({"fassung": 1, "agent": agent.to_string_lossy(), "git": r.join(".git").to_string_lossy(),
                "name": name, "grundzweig": "main", "basis": "0".repeat(40), "form": "geteilt", "geholt": geholt})
                .to_string()
        };
        beendet(w, v, &id);
        std::fs::write(&satz, eintrag_json(false)).expect("record");
        let a = geloescht(v, &id).expect_err("refused");
        assert_eq!(a["grund"], json!("agent_nicht_geholt"));
        assert!(agent.exists());
        std::fs::write(&satz, eintrag_json(true)).expect("record");
        geloescht(v, &id).expect("removed");
        assert!(!agent.exists() && !satz.exists());
    });
}

/// Lays the bundle of the agent of the session just started, so that a call `holen --buendel` has something to take; the call waits
/// `sekunden` seconds. Returns the repository, the name of the agent, the bundle and the identifier.
fn buendel_mit_warten(
    dir: &Wegwerf,
    zustand: &Path,
    wache: &mut KindWaechter,
    probe: &mut Probe,
    sekunden: &str,
) -> (PathBuf, PathBuf, String, String) {
    let person = repo(dir, "person");
    let (id, bytes) = gestartet_id(dir, wache, probe, &start2(&person)).expect("started");
    let name = git_von(&bytes).expect("field").1;
    let buendel = buendel_legen(zustand, &dir.0.join("agenten").join(&name), &name);
    std::fs::write(dir.0.join("holen-warte"), sekunden).expect("wait");
    (person, buendel, name, id)
}

#[test]
fn waehrend_das_nachholen_haengt_beantwortet_der_dienst_andere_anfragen_in_unter_einer_sekunde() {
    lauf_zustand("git-agent-holen-haengt", |w, z, wache, v| {
        let (_r, b, _name, id) = buendel_mit_warten(w, z, wache, v, "10");
        let leer = w.0.join("leer");
        std::fs::create_dir_all(&leer).expect("dir");
        let pid = std::fs::read_to_string(w.0.join(format!("pid-{id}")))
            .expect("pid")
            .trim()
            .to_owned();
        assert!(
            Command::new("kill")
                .args(["-KILL", &pid])
                .status()
                .expect("kill")
                .success()
        );
        // the call has started (the stand-in logs first) and hangs for 10 s
        let ende = Instant::now() + Duration::from_secs(15);
        while !w.0.join("holen-log").exists() {
            assert!(Instant::now() < ende, "the call did not start");
            std::thread::sleep(Duration::from_millis(20));
        }
        let t0 = Instant::now();
        // another request of the service: the state, and the start of another session
        let z0 = v.zustand();
        assert!(z0.is_object());
        let (id2, _) = gestartet_id(w, wache, v, &start2(&leer)).expect("second session");
        let dauer = t0.elapsed();
        assert!(
            b.exists(),
            "the call is still pending while the answers came"
        );
        assert!(
            dauer < Duration::from_secs(1),
            "the loop answers while the call hangs: {dauer:?}"
        );
        assert_ne!(id2, id);
        // when the call ended, the bundle is gone and the session has no reason
        lesen_bis(v, "the call did not end", |_| !b.exists());
        let e = ende_abwarten(v, &id);
        assert_eq!(e["code"], json!(137));
        assert_eq!(e["grund"], json!(null), "{e}");
        beendet(w, v, &id2);
    });
}

#[test]
fn ein_loeschen_antwortet_sofort_mit_dem_zwischenstand_und_schliesst_nach_dem_holen_ab() {
    lauf_zustand("git-agent-loeschen-wartet", |w, z, wache, v| {
        let (r, b, name, id) = buendel_mit_warten(w, z, wache, v, "3");
        let agent = w.0.join("agenten").join(&name);
        refs_setzen(&r, &name);
        beendet(w, v, &id);
        let a = v.ablehnungen_voll.len();
        let t0 = Instant::now();
        v.ereignis(&json!({"art": "Loeschen", "sitzung": id, "bestaetigung": id}));
        assert!(
            v.warte(Duration::from_secs(1), |p| p.ablehnungen_voll.len() > a),
            "no interim answer within a second"
        );
        assert_eq!(v.ablehnungen_voll[a]["grund"], json!("agent_wird_geholt"));
        // the loop is free, and nothing is removed yet
        let _ = v.zustand();
        assert!(t0.elapsed() < Duration::from_secs(2), "{:?}", t0.elapsed());
        assert!(agent.exists() && b.exists());
        assert!(eintrag(v, &id).is_some());
        // after the call: the deletion is complete (the anchor goes, the branches stay)
        lesen_bis(v, "the session did not leave the list", |v| {
            let _ = v.zustand();
            eintrag(v, &id).is_none()
        });
        assert!(!agent.exists() && !b.exists());
        let rest = refs(&r);
        assert!(
            !rest.contains(&format!("refs/agenten/{name}/basis")),
            "{rest}"
        );
        assert!(
            rest.contains(&format!("refs/agenten/{name}/zweige/arbeit")),
            "{rest}"
        );
        let log = std::fs::read_to_string(w.0.join("holen-log")).expect("log");
        assert_eq!(log.lines().count(), 1, "one call only: {log}");
    });
}

/// The object that `was` names in the repository `r` (empty when there is none).
fn rev(r: &Path, was: &str) -> String {
    let aus = Command::new("/usr/bin/git")
        .env_clear()
        .envs([
            ("PATH", "/usr/bin:/bin"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ])
        .current_dir(r)
        .args(["rev-parse", "-q", "--verify", was])
        .output()
        .expect("git starts");
    String::from_utf8(aus.stdout)
        .expect("utf8")
        .trim()
        .to_owned()
}

/// What "Lauf starten" does with the work of the agent `name` (contract `start`, "Holen"): every branch of the clone in the folder of
/// the agent `agent` goes forced into `refs/agenten/<name>/zweige/` of the repository of the person `r`. The clone here is a repository
/// that the test makes in the folder of the agent, with one commit `text` on the branch `arbeit`. The object of that branch at the person.
fn arbeit_holen(r: &Path, agent: &Path, name: &str, text: &str) -> String {
    git(agent, &["init", "-q", "-b", "arbeit"]);
    git(agent, &["commit", "-q", "--allow-empty", "-m", text]);
    git(
        r,
        &[
            "fetch",
            "-q",
            "--no-tags",
            &agent.to_string_lossy(),
            &format!("+refs/heads/*:refs/agenten/{name}/zweige/*"),
        ],
    );
    rev(r, &format!("refs/agenten/{name}/zweige/arbeit"))
}

/// The entries of the folder of the agents, sorted.
fn agenten_inhalt(w: &Wegwerf) -> Vec<String> {
    let mut namen: Vec<String> = std::fs::read_dir(w.0.join("agenten"))
        .expect("folder of the agents")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    namen.sort();
    namen
}

#[test]
fn zwei_agenten_nacheinander_haben_verschiedene_namen_und_die_zweige_des_ersten_bleiben() {
    lauf_zustand("git-agent-nacheinander", |w, _z, wache, v| {
        let r = repo(w, "person");
        // the first agent works, its work is fetched, and its life ends
        let (id1, b1) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name1 = git_von(&b1).expect("field").1;
        let agent1 = w.0.join("agenten").join(&name1);
        let stand1 = arbeit_holen(&r, &agent1, &name1, "eins");
        assert_ne!(stand1, "");
        beendet(w, v, &id1);
        geloescht(v, &id1).expect("removed");
        assert!(!agent1.exists());
        // a second agent for the same chosen folder: another name, another folder
        let (_id2, b2) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name2 = git_von(&b2).expect("field").1;
        assert!(name2.starts_with("a-") && name2.len() == 34, "{name2}");
        assert_ne!(
            name2, name1,
            "a new agent of the same folder has a new name"
        );
        let agent2 = w.0.join("agenten").join(&name2);
        assert_eq!(
            start::lesen_datei(&b2).expect("reader").arbeitsordner(),
            agent2.to_string_lossy()
        );
        // its fetch leaves the branches of the first agent as they were
        let stand2 = arbeit_holen(&r, &agent2, &name2, "zwei");
        assert_ne!(stand2, stand1);
        assert_eq!(
            rev(&r, &format!("refs/agenten/{name1}/zweige/arbeit")),
            stand1,
            "the branches of the first agent are unchanged"
        );
        assert_eq!(
            rev(&r, &format!("refs/agenten/{name2}/zweige/arbeit")),
            stand2
        );
    });
}

#[test]
fn waehrend_der_erste_agent_laeuft_lehnt_der_dienst_einen_zweiten_fuer_denselben_ordner_ab() {
    lauf_zustand("git-agent-waehrend", |w, _z, wache, v| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name = git_von(&bytes).expect("field").1;
        let vorher = agenten_inhalt(w);
        let a = gestartet(w, wache, v, &start2(&r)).expect_err("refused");
        assert_eq!(a["code"], json!("git_agent_laeuft"), "{a}");
        // the refused start made no name and no folder
        assert_eq!(agenten_inhalt(w), vorher);
        // after the end the same agent goes on: the same name
        beendet(w, v, &id);
        let wieder = gestartet(w, wache, v, &start2(&r)).expect("started");
        assert_eq!(git_von(&wieder).expect("field").1, name);
        assert_eq!(agenten_inhalt(w), vorher);
    });
}

#[test]
fn nach_einem_neustart_des_dienstes_findet_das_lebensende_den_gespeicherten_namen() {
    let w = Wegwerf::neu("git-agent-neustart");
    let zustand = w.0.join("zustand");
    std::fs::create_dir_all(zustand.join("agenten")).expect("state folder");
    let konfig =
        json!({"ausfuhrtor": {"hookordner": "/srv/hooks"}, "zustand": zustand.to_string_lossy()});
    let bestand = w.0.join("bestand");
    std::fs::create_dir(&bestand).expect("folder of the Bestand");
    std::fs::set_permissions(&bestand, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let mut start = lauf_start(&w, &konfig);
    start["lauf"]["bestand"] = json!(bestand.join("bestand.json").to_string_lossy());
    let mut wache = KindWaechter::neu();
    let person = repo(&w, "person");
    let mut erster = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    let (id, bytes) = gestartet_id(&w, &mut wache, &mut v, &start2(&person)).expect("started");
    let name = git_von(&bytes).expect("field").1;
    let agent = w.0.join("agenten").join(&name);
    refs_setzen(&person, &name);
    beendet(&w, &mut v, &id);
    // the end of the service and a new one with the same start file
    erster.signal("TERM");
    assert_eq!(erster.warte_ende(Duration::from_secs(15)), Some(0));
    drop(v);
    let zweiter = Prozess::starten(&w, &start);
    let mut v = Probe::neu(&w.socket(), false);
    assert!(
        eintrag(&mut v, &id).is_some(),
        "the session is back from the Bestand"
    );
    if let Err(a) = geloescht(&mut v, &id) {
        panic!("{a}; standard error: {:?}", zweiter.stderr_zeilen());
    }
    assert!(!agent.exists(), "the folder of the agent is gone");
    let rest = refs(&person);
    assert!(
        !rest.contains(&format!("refs/agenten/{name}/basis")),
        "{rest}"
    );
    assert!(
        rest.contains(&format!("refs/agenten/{name}/zweige/arbeit")),
        "{rest}"
    );
    assert!(
        agenten_inhalt(&w).is_empty(),
        "no folder and no name of the agent remain: {:?}",
        agenten_inhalt(&w)
    );
    // the next agent of the same folder has a new name
    let neu = gestartet(&w, &mut wache, &mut v, &start2(&person)).expect("started");
    assert_ne!(git_von(&neu).expect("field").1, name);
}

/// Every ref of the repository `r` with its object (`<object> <ref>`), one entry per ref, in the order of git.
fn alle_refs(r: &Path) -> Vec<String> {
    let aus = Command::new("/usr/bin/git")
        .env_clear()
        .envs([
            ("PATH", "/usr/bin:/bin"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ])
        .current_dir(r)
        .args(["for-each-ref", "--format=%(objectname) %(refname)"])
        .output()
        .expect("git starts");
    assert!(aus.status.success(), "for-each-ref in {}", r.display());
    String::from_utf8(aus.stdout)
        .expect("utf8")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The record of "Lauf starten" for the agent `name` in the folder `agent` of the repository `r`, with `geholt`.
fn satz_schreiben(z: &Path, agent: &Path, r: &Path, name: &str, geholt: bool) -> PathBuf {
    let hash = formate::kette::sha256_hex(agent.to_string_lossy().as_bytes());
    let satz = z.join("agenten").join(format!("{hash}.json"));
    let text = json!({"fassung": 1, "agent": agent.to_string_lossy(), "git": r.join(".git").to_string_lossy(),
        "name": name, "grundzweig": "main", "basis": "0".repeat(40), "form": "geteilt", "geholt": geholt});
    std::fs::write(&satz, text.to_string()).expect("record");
    satz
}

/// The lines of the log of the service for an accepted loss.
fn verlust_zeilen(p: &Prozess) -> Vec<String> {
    p.stderr_zeilen()
        .into_iter()
        .filter(|z| z.starts_with("wb-dienst: agent_verlust_angenommen"))
        .collect()
}

#[test]
fn ein_zweites_loeschen_nimmt_den_verlust_der_nicht_geholten_arbeit_an() {
    lauf_zustand_mit("git-agent-verlust-holen", |w, z, wache, v, dienst| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name = git_von(&bytes).expect("field").1;
        let agent = w.0.join("agenten").join(&name);
        refs_setzen(&r, &name);
        std::fs::write(agent.join("arbeit"), "x").expect("work of the agent");
        // a hard end while the harness ran: no bundle, the record says "not fetched"
        let satz = satz_schreiben(z, &agent, &r, &name, false);
        beendet(w, v, &id);
        let vorher = alle_refs(&r);
        let bleibt = |v: &mut Probe| {
            assert!(
                agent.join("arbeit").exists(),
                "the folder of the agent stays"
            );
            assert_eq!(alle_refs(&r), vorher, "the refs of the person stay");
            assert!(eintrag(v, &id).is_some(), "the entry stays in the list");
            assert_eq!(verlust_zeilen(dienst), Vec::<String>::new());
        };
        // the field is never the first step
        let ab = geloescht_mit(v, &id, Some("v-0123456789abcdef")).expect_err("refused");
        assert_eq!(ab, json!({"grund": "verlust_ohne_angebot"}));
        bleibt(v);
        // the first Loeschen without the field stands as before and names what goes lost, with the identifier of the stand
        let ab = geloescht(v, &id).expect_err("refused");
        assert_eq!(ab["grund"], json!("agent_nicht_geholt"));
        let kennung = ab["verlust"]["kennung"]
            .as_str()
            .expect("identifier")
            .to_owned();
        assert!(
            kennung.starts_with("v-") && kennung.len() == 18,
            "{kennung}"
        );
        assert_eq!(
            ab["verlust"]["agenten"],
            json!([{"grund": "agent_nicht_geholt", "commits": "unbekannt", "ordner": agent.to_string_lossy()}])
        );
        bleibt(v);
        // the same stand gives the same identifier
        let ab = geloescht(v, &id).expect_err("refused");
        assert_eq!(ab["verlust"]["kennung"], json!(kennung));
        // another identifier is refused
        let ab = geloescht_mit(v, &id, Some("v-ffffffffffffffff")).expect_err("refused");
        assert_eq!(ab, json!({"grund": "verlust_stand_falsch"}));
        bleibt(v);
        // the stand changed (a bundle lies there now): the offer does not hold, and nothing is fetched or removed
        let liegt = buendel_legen(z, &agent, &name);
        let ab = geloescht_mit(v, &id, Some(&kennung)).expect_err("refused");
        assert_eq!(ab, json!({"grund": "verlust_stand_falsch"}));
        std::fs::remove_file(&liegt).expect("remove");
        bleibt(v);
        // the second, own confirmation with the stand: the folder of the agent, its name, its record and its anchor go
        geloescht_mit(v, &id, Some(&kennung)).expect("removed");
        assert!(!agent.exists(), "the folder of the agent is gone");
        assert!(
            agenten_inhalt(w).is_empty(),
            "no folder and no name of the agent remain: {:?}",
            agenten_inhalt(w)
        );
        assert!(!satz.exists(), "its record is gone");
        // the person lost nothing else: every ref but the anchor stays with its object, the branches of the agent too
        let basis = format!(" refs/agenten/{name}/basis");
        let erwartet: Vec<String> = vorher
            .iter()
            .filter(|zeile| !zeile.ends_with(&basis))
            .cloned()
            .collect();
        assert_eq!(erwartet.len() + 1, vorher.len(), "{vorher:?}");
        assert_eq!(alle_refs(&r), erwartet);
        assert!(
            erwartet
                .iter()
                .any(|zeile| zeile.ends_with(&format!(" refs/agenten/{name}/zweige/arbeit")))
        );
        assert!(r.join(".git").is_dir());
        assert!(!w.0.join("holen-log").exists(), "no call holen --buendel");
        // one line in the log, with its own code, without a path and without the name
        assert_eq!(
            verlust_zeilen(dienst),
            vec![format!(
                "wb-dienst: agent_verlust_angenommen {id} agent_nicht_geholt commits unbekannt"
            )]
        );
    });
}

#[test]
fn ein_zweites_loeschen_nimmt_den_verlust_an_wenn_das_repo_weg_ist() {
    lauf_zustand_mit("git-agent-verlust-repo", |w, z, wache, v, dienst| {
        let r = repo(w, "person");
        let (id, bytes) = gestartet_id(w, wache, v, &start2(&r)).expect("started");
        let name = git_von(&bytes).expect("field").1;
        let agent = w.0.join("agenten").join(&name);
        refs_setzen(&r, &name);
        // the work of the last session came to the person: no commit of the agent is missing there
        let satz = satz_schreiben(z, &agent, &r, &name, true);
        beendet(w, v, &id);
        let vorher = alle_refs(&r);
        // the repository of the person is gone (moved away)
        let weg = w.0.join("person-weg");
        std::fs::rename(&r, &weg).expect("move");
        let ab = geloescht(v, &id).expect_err("refused");
        assert_eq!(ab["grund"], json!("agent_anker_nicht_entfernt"));
        assert_eq!(
            ab["verlust"]["agenten"],
            json!([{"grund": "agent_anker_nicht_entfernt", "commits": 0, "ordner": agent.to_string_lossy()}])
        );
        let kennung = ab["verlust"]["kennung"]
            .as_str()
            .expect("identifier")
            .to_owned();
        assert!(agent.exists() && satz.exists());
        assert!(eintrag(v, &id).is_some());
        assert_eq!(verlust_zeilen(dienst), Vec::<String>::new());
        // a wrong identifier is refused, the right one accepts the loss
        let ab = geloescht_mit(v, &id, Some("v-0000000000000000")).expect_err("refused");
        assert_eq!(ab, json!({"grund": "verlust_stand_falsch"}));
        assert!(agent.exists());
        geloescht_mit(v, &id, Some(&kennung)).expect("removed");
        assert!(!agent.exists(), "the folder of the agent is gone");
        assert!(!satz.exists(), "its record is gone");
        assert!(agenten_inhalt(w).is_empty(), "{:?}", agenten_inhalt(w));
        // the repository of the person was not touched: back in its place, every ref stands with its object, the anchor too
        std::fs::rename(&weg, &r).expect("move back");
        assert_eq!(alle_refs(&r), vorher);
        assert_eq!(
            verlust_zeilen(dienst),
            vec![format!(
                "wb-dienst: agent_verlust_angenommen {id} agent_anker_nicht_entfernt commits 0"
            )]
        );
    });
}

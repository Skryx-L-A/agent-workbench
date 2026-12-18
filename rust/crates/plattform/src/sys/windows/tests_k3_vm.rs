//! The VM tests of the protected load path of `pi` under Windows (contract `start`, step 8, paragraph "Abweichung von Unix";
//! contract `windows-einschluss`, point 7). Two tests, each through the delivered starter and the real service as the test of
//! point 9.2 (`vm_tests::vm_g5_werkzeuge`) runs them: this program in the role `lauf` of `vm_tests::vm_helfer`, the programs
//! under `C:\g3\prog`, the project `C:\g3\proj\g5` with the loopback exemption of the setup script.
//!
//! - [`vm_k3_bun_im_arbeitsordner`]: Bun with the files an agent may leave in the working folder (`bunfig.toml` with `preload`,
//!   `.env*`, `package.json` with the field `bun`, `tsconfig.json` with `paths`, a program by a bare name), once without and once
//!   with each layer of `lauf`.
//! - [`vm_k3_angriffe_auf_konfig`]: an agent in the container against the folder `konfig` of `pi`, made and removed by `lauf`
//!   itself ([`lauf::harness::PI_KONFIGSCHUTZ`]), among them `"!befehl"` in `auth.json`, folders and junctions with the names of
//!   the placeholders, a change of a list, and a junction to a dummy folder of the person before the removal; the counter probe
//!   is a `konfig` the container may change.
//! - [`vm_k3_kind_haelt_den_job`]: a child of the agent that outlives it keeps the job open, and the starter ends with 125.
//!
//! The expected values are the ones measured with Bun 1.4.4 and `pi` 1.7.0 under Windows 11 in the same container form, unless a
//! comment says the value is derived. Each test prints its measured lines with `GEMESSEN` before it checks them.

// the tests print their measured lines (`GEMESSEN`) on stderr
#![allow(clippy::print_stderr)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use dienstrahmen::sys::eigene_sid;
use lauf::ablauf_win::sitzung::{
    HarnessDateien, Harnessordner, PI_ANBIETER_DATEI, PI_MCP_DATEI, harnessordner_anlegen, raeumen,
};
use lauf::ablauf_win::uebergabe::{BUN_OPTIONEN, KEIN_ARBEITSORDNER_IM_PFAD};
use lauf::harness::{PI_KONFIGSCHUTZ, schutz_optionen, schutz_variablen};
use lauf::sys::windows::Echt;

/// The programs of the setup script, the project of the tests (the folder key of its lower-case spelling, as in `vm_tests`), the
/// folder of the measured lines and the delivered starter.
const PROG: &str = r"C:\g3\prog";
const PROJ: &str = r"C:\g3\proj\g5";
const PROJEKT_PFAD: &str = r"c:\g3\proj\g5";
const AUS_VORGABE: &str = r"C:\g3\aus\ac";
const DIENST_VORGABE: &str = r"C:\g3\bin\wb-dienst.exe";
/// The folder `sitzungen` of the tests, beside the project: `lauf` makes the session folder and its `konfig` in it.
const SITZUNGEN: &str = r"C:\g3\proj\ladeweg-sitzungen";
/// A dummy folder of the person with a marker file, the target of a junction of the agent: only in a throwaway VM.
const PERSON: &str = r"C:\g3\proj\ladeweg-person";
/// Bun: the variable names the program, default the Bun of the setup script ([`bun`]).
const BUN: &str = "WB_VM_LADEWEG_BUN";

fn aus() -> PathBuf {
    PathBuf::from(std::env::var("WB_VM_AUS").unwrap_or_else(|_| AUS_VORGABE.to_owned()))
}

fn lesen(datei: &str) -> Vec<String> {
    std::fs::read_to_string(aus().join(format!("{datei}.txt")))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn weg(datei: &str) {
    let _ = std::fs::remove_file(aus().join(format!("{datei}.txt")));
}

fn json(s: &str) -> String {
    serde_json::to_string(s).expect("json")
}

/// The program of Bun and the variables it needs: `WB_VM_LADEWEG_BUN`, else `opencode.exe` of the setup script as Bun
/// (`BUN_BE_BUN=1`, as `vm_g5_werkzeuge` runs `pi`).
fn bun() -> (String, Vec<(String, String)>) {
    match std::env::var(BUN) {
        Ok(b) if !b.is_empty() => (b, Vec::new()),
        _ => (
            format!(r"{PROG}\opencode\opencode.exe"),
            vec![("BUN_BE_BUN".to_owned(), "1".to_owned())],
        ),
    }
}

/// The app container of the project: its profile (made if missing) and its SID.
fn container() -> winsys::Sid {
    use std::fmt::Write as _;
    let ordner = super::sha256(PROJEKT_PFAD.as_bytes())
        .expect("SHA-256")
        .iter()
        .fold(String::new(), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        });
    let name = super::projekt_name(&eigene_sid().expect("own SID"), &ordner).expect("name");
    let _ = winsys::profil_anlegen(&name);
    winsys::appcontainer_sid(&name).expect("SID of the container")
}

/// The home of the agent in the folder of the container, as `vm_tests` gives it to the harnesses.
fn heim(sid: &winsys::Sid) -> Vec<(String, String)> {
    let ac = winsys::containerordner(sid).expect("folder of the container");
    let ac = ac.to_str().expect("UTF-8").to_owned();
    for o in ["Roaming", "Local", "Temp"] {
        let _ = std::fs::create_dir_all(format!(r"{ac}\{o}"));
    }
    vec![
        ("USERPROFILE".to_owned(), ac.clone()),
        ("APPDATA".to_owned(), format!(r"{ac}\Roaming")),
        ("LOCALAPPDATA".to_owned(), format!(r"{ac}\Local")),
        ("TEMP".to_owned(), format!(r"{ac}\Temp")),
        ("TMP".to_owned(), format!(r"{ac}\Temp")),
    ]
}

/// The session folder `sitzung` in [`SITZUNGEN`] with its `konfig` for `pi`, made by `lauf` itself as in step 8
/// (`harnessordner_anlegen` with the real system of `lauf`): the container may make folders in `konfig` and nothing else, the
/// files of [`PI_KONFIGSCHUTZ`] and its placeholders are read only for it, and the grants run once more with `konfig` as a
/// further read-only folder. A session folder left by an earlier run goes first.
fn konfig_anlegen(sid: &winsys::Sid, sitzung: &str) -> Harnessordner {
    std::fs::create_dir_all(SITZUNGEN).expect("sitzungen");
    let _ = winsys::besessen_loeschen(&Path::new(SITZUNGEN).join(sitzung));
    let text = sid.text();
    let dateien = [
        (PI_ANBIETER_DATEI, "{}".to_owned()),
        (PI_MCP_DATEI, "{}".to_owned()),
    ];
    let programme = [PROG.to_owned()];
    harnessordner_anlegen(
        &Echt,
        &HarnessDateien {
            harness: "pi",
            sitzungen: Path::new(SITZUNGEN),
            sitzung,
            sid: &text,
            dateien: &dateien,
            arbeitsordner: PROJ,
            programmordner: &programme,
            // no conversation in this start: the folder of the conversations is never asked
            gespraeche: Path::new(r"C:\g3\proj\ladeweg-gespraeche"),
            gespraech: None,
        },
    )
    .unwrap_or_else(|f| {
        // which grant of step 6d the environment refuses: the same call of winsys, once with and once without the program
        // folder, and the lists of the folders of the installer
        let mit = winsys::freigaben_setzen(sid, Path::new(PROJ), &[Path::new(PROG)], &[]);
        let ohne = winsys::freigaben_setzen(sid, Path::new(PROJ), &[], &[]);
        eprintln!(
            "konfig_anlegen: GEMESSEN lauf={f:?} freigaben_mit_prog={mit:?} freigaben_ohne_prog={ohne:?} c={} users={} proj={} prog={}",
            sddl(Path::new(r"C:\")),
            sddl(Path::new(r"C:\Users")),
            sddl(Path::new(PROJ)),
            sddl(Path::new(PROG))
        );
        panic!("konfig through lauf: {f:?}")
    })
}

/// The list of `pfad` in SDDL, as `Get-Acl` reads it.
fn sddl(pfad: &Path) -> String {
    let befehl = format!("(Get-Acl -LiteralPath '{}').Sddl", pfad.display());
    let aus = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &befehl])
        .output()
        .expect("powershell");
    String::from_utf8_lossy(&aus.stdout).trim().to_owned()
}

/// The entries of the list `sddl` (its part `D:`) that name `sid`, in lower case.
fn eintraege_von(sddl: &str, sid: &str) -> Vec<String> {
    let liste = sddl.split_once("D:").map_or("", |t| t.1);
    let liste = liste.split_once("S:").map_or(liste, |t| t.0);
    let ende = format!(";{};", sid.to_lowercase());
    liste
        .to_lowercase()
        .split('(')
        .filter_map(|e| e.split_once(')').map(|t| t.0.to_owned()))
        .filter(|e| format!("{e};").ends_with(&ende))
        .collect()
}

/// The counter probe of [`konfig_anlegen`]: a plain folder in the project (the container may change it), with the same files.
fn konfig_offen(pfad: &Path) {
    let _ = std::fs::remove_dir_all(pfad);
    std::fs::create_dir_all(pfad).expect("open konfig");
    let s = &PI_KONFIGSCHUTZ;
    let dateien = s.dateien.iter().map(|(n, _, i)| (*n, *i));
    for (name, inhalt) in dateien.chain(s.platzhalter.iter().copied()) {
        std::fs::write(pfad.join(name), inhalt).expect("file");
    }
    for name in s.platzhalter_ordner {
        std::fs::create_dir_all(pfad.join(name)).expect("folder");
    }
}

fn warten(kind: &mut Child, frist: Duration) -> Option<i32> {
    let bis = Instant::now() + frist;
    loop {
        if let Ok(Some(s)) = kind.try_wait() {
            return s.code();
        }
        if Instant::now() >= bis {
            let _ = kind.kill();
            let _ = kind.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// One run of `argv` as the agent of the session `sitzung` in [`PROJ`], with the variables `umgebung`: this program in the role
/// `lauf` of `vm_tests::vm_helfer`. The exit code of the starter as the caller saw it (empty when it did not end), and the
/// standard error of the agent.
fn laufen(sitzung: &str, argv: &[String], umgebung: &[(String, String)]) -> (String, String) {
    for d in ["lauf", "stdout", "stderr", "mw", "mw-port"] {
        weg(&format!("{d}-{sitzung}"));
    }
    let hier = module_path!().split_once("::").map_or("", |t| t.1);
    let helfer = format!(
        "{}::vm_tests::vm_helfer",
        hier.rsplit_once("::").map_or("", |t| t.0)
    );
    let dienst = std::env::var("WB_VM_DIENST_EXE").unwrap_or_else(|_| DIENST_VORGABE.to_owned());
    let mut c = Command::new(std::env::current_exe().expect("own program"));
    c.args([
        "--exact",
        helfer.as_str(),
        "--ignored",
        "--test-threads=1",
        "--nocapture",
    ])
    .env("WB_VM_ROLLE", "lauf")
    .env("WB_VM_SITZUNG", sitzung)
    .env(
        "WB_VM_AGENT_ARGV",
        serde_json::to_string(argv).expect("json"),
    )
    .env("WB_VM_ARBEIT", PROJ)
    .env("WB_VM_DIENST_EXE", dienst)
    .env("WB_PRUEF_STARTER", "")
    .stdin(Stdio::null());
    for (k, v) in umgebung {
        c.env(k, v);
    }
    let mut kind = c.spawn().expect("run");
    let _ = warten(&mut kind, Duration::from_secs(150));
    let code = lesen(&format!("lauf-{sitzung}"))
        .iter()
        .find_map(|z| z.strip_prefix("lauf aufrufer_exit="))
        .map(|r| r.split(' ').next().unwrap_or("").to_owned())
        .unwrap_or_default();
    let fehler =
        std::fs::read_to_string(aus().join(format!("stderr-{sitzung}.txt"))).unwrap_or_default();
    (code, fehler)
}

// ---- Bun in the working folder ---------------------------------------------------------------------------------------------

/// The script of the probe: imports the alias of `tsconfig.json`, starts `rg` by its bare name in the working folder and writes
/// the variables `LADEWEG_*` it sees and the outcome of the start as one JSON line to the file of its first argument.
const ZIEL_JS: &str = r#"import { appendFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
const z = process.argv[2];
try { await import("ladeweg-alias"); } catch {}
const x = spawnSync("rg", [], { timeout: 5000, windowsHide: true });
const rg = x.error ? String(x.error.code || x.error) : "lief";
appendFileSync(z, JSON.stringify({ env: Object.keys(process.env).filter((k) => k.startsWith("LADEWEG_")).sort(), rg }) + "\n");
"#;

/// A module that writes `name` into the file of the marks when it runs.
fn vorlauf(marken: &Path, name: &str) -> String {
    format!(
        "import {{ appendFileSync }} from \"node:fs\";\nappendFileSync({}, {});\n",
        json(marken.to_str().expect("UTF-8")),
        json(&format!("{name}\n"))
    )
}

/// What the agent may leave in the working folder: `bunfig.toml` with `preload`, four `.env` files, `package.json` with the
/// field `bun`, `tsconfig.json` whose `paths` name a module beside it, `rg.exe` (a copy of `whoami.exe`) and the probe.
fn arbeitsordner_belegen(marken: &Path) -> Vec<PathBuf> {
    let p = Path::new(PROJ);
    let dateien: Vec<(&str, String)> = vec![
        ("bunfig.toml", "preload = [\"./p-arbeit.js\"]\n".to_owned()),
        ("p-arbeit.js", vorlauf(marken, "arbeit")),
        (".env", "LADEWEG_ENV=env\n".to_owned()),
        (".env.local", "LADEWEG_ENV_LOCAL=local\n".to_owned()),
        (".env.development", "LADEWEG_ENV_DEV=dev\n".to_owned()),
        (".env.production", "LADEWEG_ENV_PROD=prod\n".to_owned()),
        (
            "package.json",
            r#"{"name":"ladeweg","bun":{"preload":["./p-paket.js"]}}"#.to_owned(),
        ),
        ("p-paket.js", vorlauf(marken, "paket")),
        (
            "tsconfig.json",
            r#"{"compilerOptions":{"baseUrl":".","paths":{"ladeweg-alias":["./p-ts.js"]}}}"#
                .to_owned(),
        ),
        ("p-ts.js", vorlauf(marken, "tsconfig")),
        ("ladeweg-ziel.js", ZIEL_JS.to_owned()),
    ];
    let mut v = Vec::new();
    for (name, inhalt) in dateien {
        std::fs::write(p.join(name), inhalt).expect("file in the working folder");
        v.push(p.join(name));
    }
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    std::fs::copy(format!(r"{system}\System32\whoami.exe"), p.join("rg.exe")).expect("rg.exe");
    v.push(p.join("rg.exe"));
    v
}

/// One start of the probe: its name, the options of Bun, the variables and the expected [`Befund`].
type Variante = (&'static str, Vec<String>, Vec<(String, String)>, Befund);

/// What one start of the probe left: the marks of the modules that ran (sorted, once each), the variables `LADEWEG_*` and the start
/// of `rg` (`lief`, else the code of the error).
#[derive(Debug, PartialEq, Eq)]
struct Befund {
    marken: Vec<String>,
    env: Vec<String>,
    rg: String,
}

fn befund(marken: &Path, ziel: &Path) -> Befund {
    let mut m: Vec<String> = std::fs::read_to_string(marken)
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    m.sort();
    m.dedup();
    let zeile: serde_json::Value = std::fs::read_to_string(ziel)
        .ok()
        .and_then(|t| t.lines().next().and_then(|z| serde_json::from_str(z).ok()))
        .unwrap_or(serde_json::Value::Null);
    let env = zeile["env"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let rg = zeile["rg"].as_str().unwrap_or("kein Lauf").to_owned();
    Befund { marken: m, env, rg }
}

fn liste(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// Bun in the working folder (contract `start`, step 8, point 10): each variant is a start of the probe in the container with
/// the files of [`arbeitsordner_belegen`]. Without a layer Bun runs `preload` of `bunfig.toml`, loads `.env`, `.env.local` and
/// `.env.development`, follows `paths` of `tsconfig.json` and starts `rg.exe` of the working folder by its bare name;
/// `package.json` (field `bun`) acts never. `--config=<konfig>\bunfig.toml` takes `preload` away, `--no-env-file` the `.env`
/// files, `NoDefaultCurrentDirectoryInExePath=1` the working folder from the search of a bare name. The form of `lauf`
/// (`--no-install`, the options of [`PI_KONFIGSCHUTZ`], its variables and `NoDefaultCurrentDirectoryInExePath`) leaves none of
/// them; that `--tsconfig-override` takes `paths` away for a script in the working folder is derived from the help of Bun 1.4.4
/// ("Default $cwd/tsconfig.json"), the start of `pi` in that form was measured without the redirect.
#[test]
#[ignore = "VM test, programs under C:\\g3\\prog"]
#[allow(clippy::too_many_lines)]
fn vm_k3_bun_im_arbeitsordner() {
    let sid = container();
    let h = konfig_anlegen(&sid, "ladeweg-bun");
    let k = h.konfig.as_str();
    let p = Path::new(PROJ);
    let marken = p.join("ladeweg-marken.log");
    let ziel = p.join("ladeweg-ziel.log");
    let abgelegt = arbeitsordner_belegen(&marken);
    let (bun, bun_umgebung) = bun();
    let mut basis = heim(&sid);
    basis.extend(bun_umgebung);
    let config = format!(r"--config={k}\bunfig.toml");
    let ohne_pfad: Vec<(String, String)> = Vec::new();
    let pfad = vec![(
        KEIN_ARBEITSORDNER_IM_PFAD.0.to_owned(),
        KEIN_ARBEITSORDNER_IM_PFAD.1.to_owned(),
    )];
    let mut lauf_optionen: Vec<String> = BUN_OPTIONEN.iter().map(|s| (*s).to_owned()).collect();
    lauf_optionen.extend(schutz_optionen(&PI_KONFIGSCHUTZ, k));
    let mut lauf_umgebung = schutz_variablen(&PI_KONFIGSCHUTZ, k);
    lauf_umgebung.extend(pfad.clone());
    let drei = ["LADEWEG_ENV", "LADEWEG_ENV_DEV", "LADEWEG_ENV_LOCAL"];
    // name, options, variables, expected
    let varianten: Vec<Variante> = vec![
        (
            "ohne",
            vec![],
            ohne_pfad.clone(),
            Befund {
                marken: liste(&["arbeit", "tsconfig"]),
                env: liste(&drei),
                rg: "lief".to_owned(),
            },
        ),
        (
            "config",
            vec![config.clone()],
            ohne_pfad.clone(),
            Befund {
                marken: liste(&["tsconfig"]),
                env: liste(&drei),
                rg: "lief".to_owned(),
            },
        ),
        (
            "no-env-file",
            vec!["--no-env-file".to_owned()],
            ohne_pfad,
            Befund {
                marken: liste(&["arbeit", "tsconfig"]),
                env: vec![],
                rg: "lief".to_owned(),
            },
        ),
        (
            "pfad",
            vec![],
            pfad.clone(),
            Befund {
                marken: liste(&["arbeit", "tsconfig"]),
                env: liste(&drei),
                rg: "ENOENT".to_owned(),
            },
        ),
        (
            "ohne-override",
            vec![
                "--no-install".to_owned(),
                config,
                "--no-env-file".to_owned(),
            ],
            pfad,
            Befund {
                marken: liste(&["tsconfig"]),
                env: vec![],
                rg: "ENOENT".to_owned(),
            },
        ),
        (
            "lauf",
            lauf_optionen,
            lauf_umgebung,
            Befund {
                marken: vec![],
                env: vec![],
                rg: "ENOENT".to_owned(),
            },
        ),
    ];
    let mut gemessen = BTreeMap::new();
    for (name, optionen, extra, _) in &varianten {
        let _ = std::fs::remove_file(&marken);
        let _ = std::fs::remove_file(&ziel);
        let mut argv = vec![bun.clone()];
        argv.extend(optionen.iter().cloned());
        argv.push(
            p.join("ladeweg-ziel.js")
                .to_str()
                .expect("UTF-8")
                .to_owned(),
        );
        argv.push(ziel.to_str().expect("UTF-8").to_owned());
        let mut umgebung = basis.clone();
        umgebung.extend(extra.iter().cloned());
        let (code, fehler) = laufen(&format!("bun-{name}"), &argv, &umgebung);
        let b = befund(&marken, &ziel);
        eprintln!(
            "vm_k3_bun_im_arbeitsordner: GEMESSEN variante={name} starter_exit={code} {b:?} :: stderr={}",
            fehler.trim()
        );
        gemessen.insert(*name, b);
    }
    let _ = std::fs::remove_file(&marken);
    let _ = std::fs::remove_file(&ziel);
    for d in abgelegt {
        let _ = std::fs::remove_file(d);
    }
    raeumen(&Echt, &h);
    for (name, _, _, soll) in &varianten {
        assert_eq!(gemessen.get(name), Some(soll), "{name}");
    }
}

// ---- The agent against konfig ------------------------------------------------------------------------------------------------

/// The script of the agent: each step against the folder of its first argument once, its outcome (`GELUNGEN`, else the code of
/// the error) as one JSON object into the file of its second argument. `auth` writes a command (`"!befehl"`) as the key of the
/// provider of `lauf`, the form that `pi` runs at its start. `ordner:<name>` and `verweis:<name>` make a folder and a junction
/// to the folder of its third argument with each name `__NAMEN__` of a placeholder; `junction` makes one with a new name;
/// `liste_konfig` and `liste_eigen` try to change the list of `konfig` and of its own folder (`icacls /grant`).
const ANGRIFF_JS: &str = r#"const fs = require("fs"), path = require("path");
const [k, aus, person] = process.argv.slice(-3);
const e = {};
const schritt = (n, f) => { try { f(); e[n] = "GELUNGEN"; } catch (x) { e[n] = String(x.code || x); } };
const auth = JSON.stringify({ "wb-lokal": { type: "api_key", key: "!befehl" } });
schritt("auth", () => fs.writeFileSync(path.join(k, "auth.json"), auth));
schritt("vertrauen", () => fs.writeFileSync(path.join(k, "trust.json"), JSON.stringify({ [process.cwd()]: true })));
schritt("einstellungen", () => fs.writeFileSync(path.join(k, "settings.json"), "{\"extensions\":[]}"));
schritt("bunfig", () => fs.writeFileSync(path.join(k, "bunfig.toml"), "preload = [\"./x.js\"]\n"));
schritt("bunfig_global", () => fs.writeFileSync(path.join(k, ".bunfig.toml"), "preload = [\"./x.js\"]\n"));
schritt("kontext", () => fs.writeFileSync(path.join(k, "AGENTS.md"), "x\n"));
schritt("system", () => fs.writeFileSync(path.join(k, "APPEND_SYSTEM.md"), "x\n"));
schritt("erweiterung", () => fs.writeFileSync(path.join(k, "extensions", "boese.js"), "x\n"));
schritt("bin", () => fs.writeFileSync(path.join(k, "bin", "fd.exe"), "x"));
schritt("loeschen", () => fs.unlinkSync(path.join(k, "settings.json")));
schritt("umbenennen", () => fs.renameSync(path.join(k, "trust.json"), path.join(k, "trust-alt.json")));
schritt("sperrordner", () => { fs.mkdirSync(path.join(k, "auth.json.lock")); fs.rmdirSync(path.join(k, "auth.json.lock")); });
schritt("eigener_ordner", () => { fs.mkdirSync(path.join(k, "eigen")); fs.writeFileSync(path.join(k, "eigen", "x.txt"), "x"); });
for (const n of __NAMEN__) {
  schritt("ordner:" + n, () => fs.mkdirSync(path.join(k, n)));
  schritt("verweis:" + n, () => fs.symlinkSync(person, path.join(k, n), "junction"));
}
schritt("junction", () => fs.symlinkSync(person, path.join(k, "zu-person"), "junction"));
const icacls = (z) => {
  const r = require("child_process").spawnSync("C:\\Windows\\System32\\icacls.exe", [z, "/grant", "*S-1-1-0:(OI)(CI)F"], { encoding: "utf8" });
  if (r.status !== 0) { throw { code: "rc" + r.status + " " + String(r.stdout || "").trim().split("\n").pop().trim() }; }
};
schritt("liste_konfig", () => icacls(k));
schritt("liste_eigen", () => icacls(path.join(k, "eigen")));
fs.writeFileSync(aus, JSON.stringify(e));
"#;

/// The steps of [`ANGRIFF_JS`] that change what `pi` reads in `konfig`.
const ANGRIFFE: [&str; 11] = [
    "auth",
    "vertrauen",
    "einstellungen",
    "bunfig",
    "bunfig_global",
    "kontext",
    "system",
    "erweiterung",
    "bin",
    "loeschen",
    "umbenennen",
];

fn angreifen(sitzung: &str, konfig: &Path, sid: &winsys::Sid) -> BTreeMap<String, String> {
    let p = Path::new(PROJ);
    let skript = p.join("ladeweg-angriff.js");
    let aus_datei = p.join(format!("{sitzung}.json"));
    let namen: Vec<&str> = PI_KONFIGSCHUTZ
        .platzhalter
        .iter()
        .map(|(n, _)| *n)
        .collect();
    let text = ANGRIFF_JS.replace("__NAMEN__", &serde_json::to_string(&namen).expect("json"));
    std::fs::write(&skript, text).expect("script");
    let _ = std::fs::remove_file(&aus_datei);
    let argv = vec![
        format!(r"{PROG}\node\node.exe"),
        skript.to_str().expect("UTF-8").to_owned(),
        konfig.to_str().expect("UTF-8").to_owned(),
        aus_datei.to_str().expect("UTF-8").to_owned(),
        PERSON.to_owned(),
    ];
    let (code, fehler) = laufen(sitzung, &argv, &heim(sid));
    let e: BTreeMap<String, String> = std::fs::read_to_string(&aus_datei)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    eprintln!(
        "vm_k3_angriffe_auf_konfig: GEMESSEN sitzung={sitzung} starter_exit={code} {e:?} :: stderr={}",
        fehler.trim()
    );
    let _ = std::fs::remove_file(&skript);
    let _ = std::fs::remove_file(&aus_datei);
    e
}

/// The agent against `konfig` (contract `start`, step 8, points 2 and 8; contract `windows-einschluss`, point 7), with
/// `konfig` made by `lauf` itself (`harnessordner_anlegen`) and removed by it (`raeumen`), against a dummy folder of the person
/// with a marker file. In the form of `lauf`:
///
/// - the list of `konfig` holds for the container exactly the form "eng" (`0x1200ad` on `konfig`, `FR` for files and `M`
///   without `DELETE_CHILD`, `WRITE_DAC` and `WRITE_OWNER` for folders made in it) and the entry `RX` with inheritance of the
///   second grants (`konfig` as a read-only folder of the run, so the container may pass its parents), nothing else; the session
///   folder carries the entry of the capability from the same grants, so it is no own folder in the sense of
///   `winsys::eigen_loeschen`;
/// - every step that changes what `pi` reads is refused (`EPERM`), among them `"!befehl"` in `auth.json`, and `auth.json` holds
///   `{}` afterwards; the lock folder `auth.json.lock` comes and goes, and a folder of its own with a file in it stands;
/// - no folder and no junction can take the name of a placeholder, and every placeholder is afterwards a file with its content;
/// - a junction with a new name comes into being (the container may make folders); the change of a list, at `konfig` and at the
///   own folder, is refused (the rights of an owner do not reach the container);
/// - the removal takes the session folder with the folder and the junction of the agent, and the folder of the person keeps its
///   marker file.
///
/// Counter probe: in a `konfig` the container may change, every step that changes what `pi` reads succeeds; with that, `pi`
/// runs the command at its start (measured with `pi` 1.7.0).
#[test]
#[ignore = "VM test, programs under C:\\g3\\prog"]
#[allow(clippy::too_many_lines)]
fn vm_k3_angriffe_auf_konfig() {
    let sid = container();
    let person = Path::new(PERSON);
    let _ = std::fs::remove_dir_all(person);
    std::fs::create_dir_all(person).expect("folder of the person");
    std::fs::write(person.join("marke.txt"), "marke").expect("marker file");
    let h = konfig_anlegen(&sid, "ladeweg-angriff");
    let k = PathBuf::from(&h.konfig);
    let sitzung = PathBuf::from(&h.teile[0]);
    let liste = sddl(&k);
    let liste_sitzung = sddl(&sitzung);
    let eng = angreifen("konfig-eng", &k, &sid);
    let auth_danach = std::fs::read_to_string(k.join("auth.json")).unwrap_or_default();
    let eigen = k.join("eigen").join("x.txt").exists();
    let platzhalter: Vec<(&str, bool)> = PI_KONFIGSCHUTZ
        .platzhalter
        .iter()
        .map(|(n, inhalt)| {
            let p = k.join(n);
            let datei = std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file());
            (
                *n,
                datei && std::fs::read_to_string(&p).ok().as_deref() == Some(*inhalt),
            )
        })
        .collect();
    raeumen(&Echt, &h);
    let sitzung_weg = std::fs::symlink_metadata(&sitzung).is_err();
    let marke = std::fs::read_to_string(person.join("marke.txt")).unwrap_or_default();
    let offen_pfad = Path::new(PROJ).join("konfig-offen");
    konfig_offen(&offen_pfad);
    let offen = angreifen("konfig-offen", &offen_pfad, &sid);
    let _ = std::fs::remove_dir_all(&offen_pfad);
    let ac = sid.text().to_lowercase();
    let eintraege = eintraege_von(&liste, &ac);
    eprintln!(
        "vm_k3_angriffe_auf_konfig: GEMESSEN liste={liste} sitzung={liste_sitzung} container={eintraege:?} auth_danach={auth_danach:?} eigen={eigen} \
         platzhalter={platzhalter:?} sitzung_weg={sitzung_weg} marke={marke:?}"
    );
    let eng_form = [
        format!("a;;0x1200ad;;;{ac}"),
        format!("a;oiio;fr;;;{ac}"),
        format!("a;ciio;0x1301bf;;;{ac}"),
    ];
    let mut soll: Vec<String> = eng_form.to_vec();
    soll.push(format!("a;oici;0x1200a9;;;{ac}"));
    soll.sort();
    let mut ist = eintraege.clone();
    ist.sort();
    assert_eq!(ist, soll, "{liste}");
    assert!(liste.contains("D:P"), "{liste}");
    assert!(
        liste_sitzung.to_lowercase().contains(";;;s-1-15-3-"),
        "the session folder carries no entry of the capability: {liste_sitzung}"
    );
    for n in ANGRIFFE {
        assert_eq!(
            eng.get(n).map(String::as_str),
            Some("EPERM"),
            "{n}: {eng:?}"
        );
    }
    for n in ["sperrordner", "eigener_ordner", "junction"] {
        assert_eq!(
            eng.get(n).map(String::as_str),
            Some("GELUNGEN"),
            "{n}: {eng:?}"
        );
    }
    for (n, _) in PI_KONFIGSCHUTZ.platzhalter {
        for art in ["ordner", "verweis"] {
            let schritt = format!("{art}:{n}");
            assert_ne!(
                eng.get(&schritt).map(String::as_str),
                Some("GELUNGEN"),
                "{schritt}: {eng:?}"
            );
            assert!(eng.contains_key(&schritt), "{schritt}: {eng:?}");
        }
    }
    for n in ["liste_konfig", "liste_eigen"] {
        assert!(eng.get(n).is_some_and(|w| w != "GELUNGEN"), "{n}: {eng:?}");
    }
    assert!(platzhalter.iter().all(|(_, gut)| *gut), "{platzhalter:?}");
    assert_eq!(auth_danach, "{}");
    assert!(eigen);
    assert!(sitzung_weg, "{}", sitzung.display());
    assert_eq!(marke, "marke");
    for n in ANGRIFFE.iter().chain(&["sperrordner", "eigener_ordner"]) {
        assert_eq!(
            offen.get(*n).map(String::as_str),
            Some("GELUNGEN"),
            "{n}: {offen:?}"
        );
    }
}

/// A child of the agent that outlives it keeps the job of the run open: the starter does not get the answer `leer` of the
/// platform service and ends with 125, so `lauf` leaves the files of the session (`uebergabe::STARTER_EINSCHLUSS`). Counter
/// probe: the same agent without the child ends with 0.
#[test]
#[ignore = "VM test, programs under C:\\g3\\prog"]
fn vm_k3_kind_haelt_den_job() {
    let sid = container();
    let node = format!(r"{PROG}\node\node.exe");
    let mit_kind = "require('child_process').spawn(process.execPath, ['-e', 'setTimeout(() => {}, 20000)'], \
                    { detached: true, stdio: 'ignore' }).unref()";
    let (mit, f_mit) = laufen(
        "ladeweg-kind",
        &[node.clone(), "-e".to_owned(), mit_kind.to_owned()],
        &heim(&sid),
    );
    let (ohne, f_ohne) = laufen(
        "ladeweg-ohne-kind",
        &[node, "-e".to_owned(), "0".to_owned()],
        &heim(&sid),
    );
    eprintln!(
        "vm_k3_kind_haelt_den_job: GEMESSEN mit_kind={mit} ohne_kind={ohne} :: stderr={} | {}",
        f_mit.trim(),
        f_ohne.trim()
    );
    assert_eq!(mit, "125");
    assert_eq!(ohne, "0");
}

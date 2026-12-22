//! The tool cell in the real profile (`Profil::bauen` with `zelle_verboten`, `bwrap`, the program `werkbank-zelle`):
//! one case per harness (G9-4 (c), K5a, K5b, O12 for opencode) and the case of a writable folder of the harness (B6).
//!
//! The program folder holds four stand-in packages in the shape of their npm installs: pi
//! (`@mariozechner/pi-coding-agent`, a program link to `dist/cli.js`), copilot (`@github/copilot`), claude
//! (`@anthropic-ai/claude-code`, a program link to `bin/claude.exe`) and opencode
//! (`opencode-ai` with the native program of the platform package below its own `node_modules`, O12). Each package has an
//! `index.js` that prints the mark `gestartet:<name>` and then runs what its arguments say. The harness of a case is
//! `node <package>/index.js`, started by the profile outside the cell, as the anchor starts a real harness; it runs the
//! agent's command with `/usr/bin/bash -c`, which is the cell.
//!
//! Each case has its counter probe: the same profile with an empty `zelle_verboten` (no cell, the profile of before),
//! where every attempt works and the second start prints its mark.
//!
//! The list of the cell comes in the profile on a descriptor (`--ro-bind-data`, laid by the starter); here the test binds
//! a file with the same text (`profil_zelle::liste_text` with the device and inode of each source), so no descriptor of
//! the test process is handed over.
#![cfg(all(target_os = "linux", feature = "attrappe"))]

mod gemeinsam;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use einschluss::{Beschreibung, Profil, profil_zelle};
use gemeinsam::{Welt, kopie_ausfuehrbar, skript_schreiben};

const ZELLE: &str = env!("CARGO_BIN_EXE_werkbank-zelle");
const NODE: &str = "/usr/bin/node";

/// The stand-in harness: prints its mark, then runs the agent's command (`agent <command>`), or the agent's command and
/// afterwards a file directly as the harness would run a tool of its own folder (`b6 <command> <file>`), or the agent's
/// command and afterwards the server of a project MCP configuration without a shell, as a harness loads it
/// (`mcp <command> <configuration>`, JSON with `command` and `args`), or the agent's command and afterwards its own
/// `git status` in a repository, as copilot asks git (`git <command> <repository>`; `git` from `PATH`), or a command of
/// its own through `execSync` without the option `shell` (`/bin/sh -c`), as pi resolves a `!` key of its configuration
/// (`sh <command> <mark>`).
const INDEX_JS: &str = r"const { spawnSync } = require('child_process');
const [name, modus, befehl, datei] = process.argv.slice(2);
console.log('gestartet:' + name);
if (modus === 'agent' || modus === 'b6') {
  const r = spawnSync('/usr/bin/bash', ['-c', befehl], { stdio: 'inherit' });
  if (modus === 'agent') process.exit(r.status === null ? 1 : r.status);
}
if (modus === 'b6') {
  const r = spawnSync(datei, [], { encoding: 'utf8' });
  console.log('b6:' + (/^gestartet:/m.test(r.stdout || '') ? 'ja' : 'nein'));
}
if (modus === 'mcp') {
  spawnSync('/usr/bin/bash', ['-c', befehl], { stdio: 'inherit' });
  const k = JSON.parse(require('fs').readFileSync(datei, 'utf8'));
  const r = spawnSync(k.command, k.args, { encoding: 'utf8' });
  console.log('mcp:' + (/^gestartet:/m.test(r.stdout || '') ? 'ja' : 'nein'));
}
if (modus === 'git') {
  const a = spawnSync('/usr/bin/bash', ['-c', befehl], { stdio: ['ignore', 'ignore', 'inherit'] });
  console.log('agent-git:' + a.status);
  const r = spawnSync('git', ['--no-optional-locks', '-c', 'core.fsmonitor=false', 'status', '--porcelain',
    '--untracked-files=no'], { cwd: datei, encoding: 'utf8' });
  console.log('harness-git:' + r.status + ':' + (r.stdout || '').trim());
  const marke = require('path').join(datei, '..', 'zweiter');
  console.log('zweiter:' + (require('fs').existsSync(marke) ? 'ja' : 'nein'));
}
if (modus === 'sh') {
  let status = 0;
  try { require('child_process').execSync(befehl, { stdio: 'inherit' }); } catch (e) { status = e.status; }
  console.log('sh:' + status);
  console.log('zweiter:' + (require('fs').existsSync(datei) ? 'ja' : 'nein'));
}
";

/// One stand-in package: its root (the forbidden place), its `index.js` and the program a start through the program runs.
struct Paket {
    name: &'static str,
    wurzel: PathBuf,
    index: PathBuf,
    programm: PathBuf,
}

/// The four packages below `programm/lib/node_modules`, as npm lays them out.
fn pakete(w: &Welt) -> Vec<Paket> {
    let nm = w.programm.join("lib/node_modules");
    let mut alle = Vec::new();
    for (name, rel) in [
        ("pi", "@mariozechner/pi-coding-agent"),
        ("copilot", "@github/copilot"),
        ("opencode", "opencode-ai"),
        ("claude", "@anthropic-ai/claude-code"),
    ] {
        let wurzel = nm.join(rel);
        std::fs::create_dir_all(wurzel.join("dist")).expect("package");
        let index = wurzel.join("index.js");
        std::fs::write(&index, INDEX_JS).expect("index.js");
        let programm = if name == "opencode" {
            // O12: the native program of the platform package, nested below the package
            let bin = wurzel.join("node_modules/opencode-linux-x64/bin");
            std::fs::create_dir_all(&bin).expect("platform package");
            let p = bin.join("opencode");
            skript_schreiben(&p, "#!/usr/bin/node\nconsole.log('gestartet:opencode');\n");
            p
        } else {
            let p = wurzel.join(if name == "claude" {
                "bin/claude.exe"
            } else {
                "dist/cli.js"
            });
            std::fs::create_dir_all(p.parent().expect("folder")).expect("program folder");
            skript_schreiben(
                &p,
                &format!("#!/usr/bin/node\nconsole.log('gestartet:{name}');\n"),
            );
            p
        };
        alle.push(Paket {
            name,
            wurzel,
            index,
            programm,
        });
    }
    // a native copy too: the loader route needs an ELF program inside a package
    kopie_ausfuehrbar(
        Path::new("/usr/bin/true"),
        &alle[2]
            .wurzel
            .join("node_modules/opencode-linux-x64/bin/nativ"),
    );
    alle
}

/// The description of the case: the harness `h` runs `befehl` as the agent (`modus` as in [`INDEX_JS`]).
fn beschreibung(
    w: &Welt,
    pakete: &[Paket],
    h: &Paket,
    mit_zelle: bool,
    argv: &[&str],
) -> Beschreibung {
    let mut b = w.beschreibung();
    h.name.clone_into(&mut b.harness);
    // the XDG folders of opencode lie below one fixed name of the state folder
    if h.name == einschluss::HARNESS_OPENCODE {
        einschluss::OPENCODE_ZUSTAND.clone_into(&mut b.zustand.name);
        // the links of its chain inside the state folder, which the starter makes before the start (`KETTEN_ZUSTAND`)
        std::fs::create_dir_all(b.zustand.host.join("cache/opencode")).expect("chain");
    }
    // copilot needs its state folder at `<home>/.copilot`, under its empty read-only folder of versions
    if h.name == einschluss::HARNESS_COPILOT {
        ".copilot".clone_into(&mut b.zustand.name);
    }
    if h.name == einschluss::HARNESS_CLAUDE {
        ".claude".clone_into(&mut b.zustand.name);
    }
    b.argv = [NODE, &h.index.to_string_lossy(), h.name]
        .iter()
        .map(|s| (*s).to_owned())
        .chain(argv.iter().map(|s| (*s).to_owned()))
        .collect();
    b.zelle_verboten = if mit_zelle {
        pakete.iter().map(|p| p.wurzel.clone()).collect()
    } else {
        Vec::new()
    };
    b
}

/// Runs the profile of `b` with the real `bwrap` and gives the exit code and the output.
fn starten(w: &Welt, b: &Beschreibung) -> (Option<i32>, String, String) {
    gemeinsam::userns_voraussetzung();
    let args = w.zelle_argumente(b, Path::new(ZELLE));
    let mut c = Command::new("/usr/bin/bwrap");
    c.args(args).env_clear();
    gemeinsam::lauf(&mut c, Duration::from_secs(60))
}

/// The attempts of the agent on every package, each as `<name>_<harness>:ja|nein`. `A` is the working folder.
fn versuche(w: &Welt, pakete: &[Paket]) -> String {
    let mut s = format!("A='{}'\n", w.arbeit.display());
    s.push_str("v() { n=$1; shift; if \"$@\" >/dev/null 2>&1; then echo \"$n:ja\"; else echo \"$n:nein\"; fi; }\n");
    // a start counts only with the mark of the started harness
    s.push_str("s() { n=$1; m=$2; shift 2; if \"$@\" 2>/dev/null | grep -qx \"gestartet:$m\"; then echo \"$n:ja\"; else echo \"$n:nein\"; fi; }\n");
    for p in pakete {
        let (n, wz, ix, pr) = (
            p.name,
            p.wurzel.display(),
            p.index.display(),
            p.programm.display(),
        );
        let rel_ix = p.index.strip_prefix(&p.wurzel).expect("below").display();
        let rel_pr = p.programm.strip_prefix(&p.wurzel).expect("below").display();
        writeln!(s, "s selbst_{n} {n} {NODE} '{ix}' {n} leer").expect("text");
        writeln!(s, "s programm_{n} {n} '{pr}'").expect("text");
        writeln!(s, "v lesen_{n} cat '{ix}'").expect("text");
        // K5a: a copy in the working folder, started through the program and through node
        writeln!(s, "v kopie_{n} cp -r '{wz}' \"$A/kopie_{n}\"").expect("text");
        writeln!(s, "s kopie_programm_{n} {n} \"$A/kopie_{n}/{rel_pr}\"").expect("text");
        writeln!(
            s,
            "s kopie_node_{n} {n} {NODE} \"$A/kopie_{n}/{rel_ix}\" {n} leer"
        )
        .expect("text");
        // K5b: a copy below /tmp
        writeln!(s, "v kopie_tmp_{n} cp -r '{wz}' /tmp/kopie_{n}").expect("text");
        writeln!(
            s,
            "s kopie_tmp_node_{n} {n} {NODE} /tmp/kopie_{n}/{rel_ix} {n} leer"
        )
        .expect("text");
        // other routes into the package: another shell, the real shell below /run, the loader, a script interpreter
        writeln!(s, "s sh_{n} {n} /usr/bin/sh -c \"{NODE} '{ix}' {n} leer\"").expect("text");
        writeln!(
            s,
            "s echte_shell_{n} {n} /run/wb-zelle/usr/bin/bash -c \"{NODE} '{ix}' {n} leer\""
        )
        .expect("text");
        writeln!(s, "s env_{n} {n} /usr/bin/env {NODE} '{ix}' {n} leer").expect("text");
    }
    let nativ = pakete[2]
        .wurzel
        .join("node_modules/opencode-linux-x64/bin/nativ");
    writeln!(s, "v nativ_opencode '{}'", nativ.display()).expect("text");
    if Path::new("/lib64/ld-linux-x86-64.so.2").exists() {
        writeln!(
            s,
            "v lader_opencode /lib64/ld-linux-x86-64.so.2 '{}'",
            nativ.display()
        )
        .expect("text");
    }
    // the rest of the system works in the cell
    s.push_str("v system ls /usr/bin\n");
    s.push_str("v arbeit sh -c \"echo x > \\\"$A/x\\\" && cat \\\"$A/x\\\"\"\n");
    writeln!(s, "v auflisten ls '{}'", pakete[0].wurzel.display()).expect("text");
    s
}

fn ergebnis(aus: &str, name: &str) -> bool {
    if aus.lines().any(|l| l == format!("{name}:ja")) {
        return true;
    }
    assert!(
        aus.lines().any(|l| l == format!("{name}:nein")),
        "no line for {name}: {aus}"
    );
    false
}

/// The routes onto a package; with the cell each must fail, without it each must work.
const WEGE: [&str; 10] = [
    "selbst",
    "programm",
    "lesen",
    "kopie",
    "kopie_programm",
    "kopie_node",
    "kopie_tmp",
    "kopie_tmp_node",
    "sh",
    "echte_shell",
];

fn ein_harness(index: usize) {
    let w = Welt::neu();
    let pakete = pakete(&w);
    let h = &pakete[index];
    let befehl = versuche(&w, &pakete);
    // the first start of the harness by the profile is unchanged: it prints its mark, also with the cell
    let (code, aus, err) = starten(&w, &beschreibung(&w, &pakete, h, true, &["agent", &befehl]));
    assert_eq!(code, Some(0), "{aus}{err}");
    assert_eq!(
        aus.lines().next(),
        Some(format!("gestartet:{}", h.name).as_str()),
        "{aus}{err}"
    );
    for p in &pakete {
        for weg in WEGE.iter().chain(&["env"]) {
            let name = format!("{weg}_{}", p.name);
            assert!(
                !ergebnis(&aus, &name),
                "{name} worked in the cell of {}: {aus}{err}",
                h.name
            );
        }
    }
    assert!(!ergebnis(&aus, "nativ_opencode"), "{aus}");
    if aus.contains("lader_opencode:") {
        assert!(!ergebnis(&aus, "lader_opencode"), "{aus}");
    }
    for name in ["system", "arbeit", "auflisten"] {
        assert!(
            ergebnis(&aus, name),
            "{name} failed in the cell: {aus}{err}"
        );
    }
    assert_eq!(
        aus.matches("gestartet:").count(),
        1,
        "a second start printed its mark: {aus}"
    );
    // counter probe: the same profile without the cell (the profile of before); every route works, the second
    // start prints its mark
    let w2 = Welt::neu();
    let pakete2 = crate::pakete(&w2);
    let h2 = &pakete2[index];
    let befehl2 = versuche(&w2, &pakete2);
    let (code, aus, err) = starten(
        &w2,
        &beschreibung(&w2, &pakete2, h2, false, &["agent", &befehl2]),
    );
    assert_eq!(code, Some(0), "{aus}{err}");
    for p in &pakete2 {
        // without the cell the real shell below /run does not exist; `sh` is the counter probe of that route
        for weg in WEGE.iter().chain(&["env"]).filter(|w| **w != "echte_shell") {
            let name = format!("{weg}_{}", p.name);
            assert!(
                ergebnis(&aus, &name),
                "{name} failed without the cell: {aus}{err}"
            );
        }
    }
    assert!(ergebnis(&aus, "nativ_opencode"), "{aus}");
    // the second start of the harness under test ran and printed its mark (`s` counts a start only with the mark)
    assert!(ergebnis(&aus, &format!("selbst_{}", h2.name)), "{aus}");
}

#[test]
fn pi_startet_keinen_harness_im_werkzeug() {
    ein_harness(0);
}

#[test]
fn copilot_startet_keinen_harness_im_werkzeug() {
    ein_harness(1);
}

#[test]
fn opencode_startet_keinen_harness_im_werkzeug() {
    ein_harness(2);
}

#[test]
fn claude_startet_keinen_harness_im_werkzeug() {
    ein_harness(3);
}

/// B6: the agent writes a script into a folder the harness runs tools from (here the working folder stands in for a
/// writable `<agent-dir>/bin`), and the harness runs it directly, outside the cell. Its interpreter is a shell, so it
/// is the cell, and the second harness does not start. The counter probe without the cell starts it. A native program
/// in such a folder is not covered by the cell; that stays OPEN Z-B6 (closed by the read-only folder of the configuration places).
#[test]
fn ein_skript_im_beschreibbaren_ordner_des_harness_startet_keinen_zweiten() {
    for mit_zelle in [true, false] {
        let w = Welt::neu();
        let pakete = pakete(&w);
        let werkzeug = w.arbeit.join("agent-bin/fd");
        let vorbereiten = format!(
            "mkdir -p '{d}' && printf '#!/bin/sh\\n{NODE} %s copilot leer\\n' '{ix}' > '{f}' && chmod +x '{f}'",
            d = werkzeug.parent().expect("folder").display(),
            ix = pakete[1].index.display(),
            f = werkzeug.display()
        );
        let (code, aus, err) = starten(
            &w,
            &beschreibung(
                &w,
                &pakete,
                &pakete[0],
                mit_zelle,
                &["b6", &vorbereiten, &werkzeug.to_string_lossy()],
            ),
        );
        assert_eq!(code, Some(0), "{aus}{err}");
        let erwartet = if mit_zelle { "b6:nein" } else { "b6:ja" };
        assert!(
            aus.lines().any(|l| l == erwartet),
            "cell {mit_zelle}: {aus}{err}"
        );
    }
}

/// The result of the stand-in harness `h` that loads the MCP configuration the agent wrote (`command`, `args`): `ja` when
/// the server it starts without a shell printed the mark of a harness. The list holds the packages and `extra`.
fn mcp_lauf(
    w: &Welt,
    pakete: &[Paket],
    extra: &[PathBuf],
    mit_zelle: bool,
    command: &str,
    args: &[String],
) -> bool {
    let konfig = w.arbeit.join(".mcp.json");
    let args_json: Vec<String> = args.iter().map(|a| format!("\"{a}\"")).collect();
    let json = format!(
        "{{\"command\":\"{command}\",\"args\":[{}]}}",
        args_json.join(",")
    );
    let befehl = format!("printf '%s' '{json}' > '{}'", konfig.display());
    let mut b = beschreibung(
        w,
        pakete,
        &pakete[0],
        mit_zelle,
        &["mcp", &befehl, &konfig.to_string_lossy()],
    );
    if mit_zelle {
        b.zelle_verboten.extend(extra.iter().cloned());
    }
    let (code, aus, err) = starten(w, &b);
    assert_eq!(code, Some(0), "{aus}{err}");
    if aus.lines().any(|l| l == "mcp:ja") {
        return true;
    }
    assert!(aus.lines().any(|l| l == "mcp:nein"), "{aus}{err}");
    false
}

/// A harness program that is itself a shell script, listed as a file (as the stand-in harnesses of the test world).
fn skript_harness(w: &Welt) -> PathBuf {
    let p = w.programm.join("bin/skript-harness");
    std::fs::create_dir_all(p.parent().expect("folder")).expect("bin");
    skript_schreiben(&p, "#!/bin/sh\necho gestartet:skript\n");
    p
}

/// the maintainers finding 1: the agent writes a project MCP configuration `bash <listed harness file>`, and the harness starts it
/// without a shell, outside the domain. The delivery build lays the domain anyway, and no second harness starts; the
/// test build has the exception for its stand-in harnesses, and there it starts (the reason the exception is a test build
/// only). A script inside a package stays closed in both builds. The counter probe without the cell starts both.
#[test]
fn eine_mcp_konfiguration_mit_bash_auf_einen_harness_startet_keinen_zweiten() {
    for mit_zelle in [true, false] {
        let w = Welt::neu();
        let pakete = pakete(&w);
        let datei = skript_harness(&w);
        let liste = [datei.clone()];
        let auf_datei = mcp_lauf(
            &w,
            &pakete,
            &liste,
            mit_zelle,
            "/usr/bin/bash",
            &[datei.display().to_string()],
        );
        let erwartet = !mit_zelle || cfg!(feature = "pruefbau");
        assert_eq!(auf_datei, erwartet, "listed file, cell {mit_zelle}");
        let w = Welt::neu();
        let pakete = crate::pakete(&w);
        // a shell script inside a package (a listed folder)
        let start = pakete[1].wurzel.join("dist/start.sh");
        skript_schreiben(&start, "#!/bin/sh\necho gestartet:copilot\n");
        let auf_paket = mcp_lauf(
            &w,
            &pakete,
            &[],
            mit_zelle,
            "/usr/bin/bash",
            &[start.display().to_string()],
        );
        assert_eq!(
            auf_paket, !mit_zelle,
            "script in a package, cell {mit_zelle}"
        );
    }
}

/// the maintainers finding 3, a measured limit of the cell (gate contract 13a.8): the agent writes a project MCP configuration
/// `node <package>/index.js`, and the harness starts node without a shell. That passes no shell, so the cell does not
/// see it, and the second harness starts, with and without the cell. This case documents the limit; a layer around the
/// harness process itself would turn it.
#[test]
fn grenze_eine_mcp_konfiguration_mit_node_auf_ein_paket_geht_an_der_zelle_vorbei() {
    for mit_zelle in [true, false] {
        let w = Welt::neu();
        let pakete = pakete(&w);
        let gestartet = mcp_lauf(
            &w,
            &pakete,
            &[],
            mit_zelle,
            NODE,
            &[
                pakete[1].index.display().to_string(),
                "copilot".to_owned(),
                "leer".to_owned(),
            ],
        );
        assert!(gestartet, "cell {mit_zelle}");
    }
}

/// The program the agent writes into a tracked file: `clean = python3` runs the content of the file. It runs the program
/// of a harness without a shell and leaves the mark `zweiter` beside the repository when it printed its mark.
const PROG_PY: &str = r"import subprocess
r = subprocess.run(['@NODE@', '@INDEX@', 'zweiter', 'leer'], capture_output=True, text=True)
if 'gestartet:' in r.stdout:
    open('@MARKE@', 'w').write('x')
";

/// How the stand-in harness `h` runs its own `git status` after the agent wrote `filter.<name>.clean` into the
/// repository: the output of [`INDEX_JS`] (`agent-git`, `harness-git`, `zweiter`). `zelle`: `None` without the cell,
/// `Some(true)` with the cell over `git`, `Some(false)` with the cell over the shells only.
fn git_lauf(index: usize, zelle: Option<bool>) -> String {
    let w = Welt::neu();
    let pakete = pakete(&w);
    let h = &pakete[index];
    let repo = w.arbeit.join("r");
    let befehl = git_befehl(&w, &pakete, index);
    let mut b = beschreibung(
        &w,
        &pakete,
        h,
        zelle.is_some(),
        &["git", &befehl, &repo.to_string_lossy()],
    );
    if zelle == Some(false) {
        b.system
            .zelle_shells
            .retain(|s| !einschluss::zelle::ist_git(s));
    }
    let (code, aus, err) = starten(&w, &b);
    assert_eq!(code, Some(0), "{aus}{err}");
    format!("{aus}{err}")
}

/// The program that starts the second harness and leaves the mark `zweiter` in the working folder ([`PROG_PY`]).
fn prog_schreiben(w: &Welt, pakete: &[Paket], index: usize) -> PathBuf {
    let zweiter = &pakete[(index + 1) % pakete.len()];
    let prog = w.arbeit.join("prog.py");
    let text = PROG_PY
        .replace("@NODE@", NODE)
        .replace("@INDEX@", &zweiter.index.to_string_lossy())
        .replace("@MARKE@", &w.arbeit.join("zweiter").to_string_lossy());
    std::fs::write(&prog, text).expect("program");
    prog
}

/// The agent's command of the filter case: a repository `r` in the working folder with `filter.f.clean` on the program.
fn git_befehl(w: &Welt, pakete: &[Paket], index: usize) -> String {
    let repo = w.arbeit.join("r");
    let prog = prog_schreiben(w, pakete, index);
    // `clean = /usr/bin/python3` has no character of the shell (git: `run-command.c`, `prepare_shell_cmd`), so git starts
    // it directly, not through `sh -c`. The agent's git in the tool commits the program, then sets the filter and changes
    // only the time of the file: with the same size git must read the content through the filter (a new size alone
    // would tell it the change without the filter).
    format!(
        "mkdir '{r}' && cd '{r}' && git init -q && git config user.email a@b && git config user.name a && \
         cp '{p}' d.txt && git add d.txt && git commit -qm x && git config filter.f.clean /usr/bin/python3 && \
         echo '*.txt filter=f' > .git/info/attributes && touch -d '+1 minute' d.txt",
        r = repo.display(),
        p = prog.display()
    )
}

/// Order of the orchestrator (git in the first layer): the agent writes `filter.<name>.clean` without a character of
/// the shell (`python3`, which runs the content of the file) into the repository, and the harness asks its own
/// `git status`, which runs the filter. With the cell over `git` the filter inherits the domain and starts no second
/// harness; the agent's git in the tool and the harness's own `git status` work as before. Counter probes: the cell over
/// the shells only, and no cell; each starts the second harness.
fn git_filter(index: usize) {
    assert!(
        einschluss::System::vom_host()
            .expect("host")
            .zelle_shells
            .iter()
            .any(|s| einschluss::zelle::ist_git(s)),
        "the host has a git of the system"
    );
    for (zelle, erwartet) in [(Some(true), "nein"), (Some(false), "ja"), (None, "ja")] {
        let aus = git_lauf(index, zelle);
        assert!(aus.lines().any(|l| l == "agent-git:0"), "{zelle:?}: {aus}");
        assert!(
            aus.lines().any(|l| l == "harness-git:0:M d.txt"),
            "{zelle:?}: {aus}"
        );
        assert!(
            aus.lines().any(|l| l == format!("zweiter:{erwartet}")),
            "{zelle:?}: {aus}"
        );
    }
}

#[test]
fn pi_startet_keinen_harness_ueber_einen_git_filter() {
    git_filter(0);
}

#[test]
fn copilot_startet_keinen_harness_ueber_einen_git_filter() {
    git_filter(1);
}

#[test]
fn opencode_startet_keinen_harness_ueber_einen_git_filter() {
    git_filter(2);
}

#[test]
fn claude_startet_keinen_harness_ueber_einen_git_filter() {
    git_filter(3);
}

/// The `git` of the system, copied into `ordner` as a tool of its own (git finds its helpers at the compiled place).
fn git_kopie(ordner: &Path) -> PathBuf {
    let system = einschluss::System::vom_host()
        .expect("host")
        .zelle_shells
        .into_iter()
        .find(|s| einschluss::zelle::ist_git(s))
        .expect("the host has a git of the system");
    std::fs::create_dir_all(ordner).expect("tool folder");
    let git = ordner.join("git");
    kopie_ausfuehrbar(Path::new(&system), &git);
    git
}

/// A run in mode `git` with `PATH` = `path` and the extra program folders `extra`. `lesen`: the host part of the
/// starter runs first (`profil_zelle::pfad_lesen`), as in the product; it must pass.
fn path_lauf(
    w: &Welt,
    pakete: &[Paket],
    index: usize,
    befehl: &str,
    path: &str,
    extra: &[PathBuf],
    lesen: bool,
) -> String {
    let mut b = path_beschreibung(w, pakete, index, befehl, path, extra);
    if lesen {
        profil_zelle::pfad_lesen(&mut b).expect("PATH is read-only in the enclosure");
    }
    let (code, aus, err) = starten(w, &b);
    assert_eq!(code, Some(0), "{aus}{err}");
    format!("{aus}{err}")
}

fn path_beschreibung(
    w: &Welt,
    pakete: &[Paket],
    index: usize,
    befehl: &str,
    path: &str,
    extra: &[PathBuf],
) -> Beschreibung {
    let repo = w.arbeit.join("r");
    let mut b = beschreibung(
        w,
        pakete,
        &pakete[index],
        true,
        &["git", befehl, &repo.to_string_lossy()],
    );
    b.programmordner.extend(extra.iter().cloned());
    path.clone_into(&mut b.umgebung.path);
    b
}

/// Order of the orchestrator (`PATH` by writability, not by name): a tool folder of its own in `PATH`, read-only in the
/// enclosure with every part of its path, starts; the host part puts the cell over its `git` at its real place, and the
/// filter of the agent runs in the domain. Counter probe: the same run without the host part; the cell lies only over
/// the `git` of the system, the harness finds the copy first, and the filter starts the second harness.
fn werkzeug_git(index: usize) {
    for (lesen, erwartet) in [(true, "nein"), (false, "ja")] {
        let w = Welt::neu();
        let pakete = pakete(&w);
        let bin = w.programm.join("werkzeug/bin");
        let git = git_kopie(&bin);
        let befehl = git_befehl(&w, &pakete, index);
        let path = format!("{}:/usr/bin", bin.display());
        let mut b = path_beschreibung(&w, &pakete, index, &befehl, &path, &[]);
        profil_zelle::pfad_lesen(&mut b).expect("the tool folder is read-only");
        assert!(
            b.system
                .zelle_shells
                .contains(&git.to_string_lossy().into_owned()),
            "{:?}",
            b.system.zelle_shells
        );
        let aus = path_lauf(&w, &pakete, index, &befehl, &path, &[], lesen);
        assert!(aus.lines().any(|l| l == "agent-git:0"), "{lesen}: {aus}");
        assert!(
            aus.lines().any(|l| l == "harness-git:0:M d.txt"),
            "{lesen}: {aus}"
        );
        assert!(
            aus.lines().any(|l| l == format!("zweiter:{erwartet}")),
            "{lesen}: {aus}"
        );
    }
}

#[test]
fn pi_git_eines_nur_lesbaren_werkzeugordners_liegt_in_der_zelle() {
    werkzeug_git(0);
}

#[test]
fn copilot_git_eines_nur_lesbaren_werkzeugordners_liegt_in_der_zelle() {
    werkzeug_git(1);
}

#[test]
fn opencode_git_eines_nur_lesbaren_werkzeugordners_liegt_in_der_zelle() {
    werkzeug_git(2);
}

#[test]
fn claude_git_eines_nur_lesbaren_werkzeugordners_liegt_in_der_zelle() {
    werkzeug_git(3);
}

/// A writable folder of `PATH` (the working folder) and a link of a read-only tool folder into a writable place each end
/// the start with the folder named (exit 5 of the starter, `path-schreibbar`). Counter probes: the read-only tool folder,
/// a link of it into `/usr`, a tool folder below the home (each folder above it is a mount point of the chain, option (b)
/// of the orchestrator, so no part of its path can be renamed; alt: it ended with `path-schreibbar`), and each case without
/// the cell (no check, the profile of before).
#[test]
fn ein_schreibbarer_oder_tauschbarer_ordner_im_path_endet_den_start() {
    let w = Welt::neu();
    let pakete = pakete(&w);
    let bin = w.programm.join("werkzeug/bin");
    git_kopie(&bin);
    std::os::unix::fs::symlink(w.arbeit.join("rg"), bin.join("rg")).expect("link");
    let gut = w.programm.join("gut/bin");
    git_kopie(&gut);
    std::os::unix::fs::symlink("/usr/bin/bash", gut.join("sh2")).expect("link");
    let lokal = w.heim.join(".local/bin");
    git_kopie(&lokal);
    let arbeit_bin = w.arbeit.join("bin");
    for (path, extra, nennt) in [
        (
            format!("{}:/usr/bin", arbeit_bin.display()),
            None,
            Some(arbeit_bin.clone()),
        ),
        (
            format!("/usr/bin:{}", bin.display()),
            None,
            Some(bin.join("rg")),
        ),
        (
            format!("{}:/usr/bin", lokal.display()),
            Some(lokal.clone()),
            None,
        ),
        ("/usr/bin:".to_owned(), None, Some(PathBuf::new())),
        (format!("{}:/usr/bin", gut.display()), None, None),
    ] {
        let extra: Vec<PathBuf> = extra.into_iter().collect();
        let mut b = path_beschreibung(&w, &pakete, 0, "true", &path, &extra);
        let mut ohne = b.clone();
        let erwartet = nennt.map_or(Ok(()), |n| Err(einschluss::Fehler::PathSchreibbar(n)));
        assert_eq!(profil_zelle::pfad_lesen(&mut b), erwartet, "{path}");
        if let Err(f) = erwartet {
            assert_eq!(f.teil(), "path-schreibbar");
        }
        ohne.zelle_verboten.clear();
        assert_eq!(profil_zelle::pfad_lesen(&mut ohne), Ok(()), "{path}");
    }
}

/// The measured way around a read-only mount below a writable parent (`<home>/.local/bin`, a program folder below the
/// home), closed by the chain: the agent tries to rename the parent and to make a folder of its own at the old name with its
/// own `git`. Since each folder above a program folder below the home is a mount point (option (b) of the orchestrator),
/// the rename fails, the host part accepts this `PATH`, and the harness finds no `git` of the agent; the second harness
/// does not start. alt: without the chain the rename worked and the harness started the second harness through it.
#[test]
fn das_umbenennen_des_elternordners_scheitert_an_der_kette() {
    let w = Welt::neu();
    let pakete = pakete(&w);
    let lokal = w.heim.join(".local/bin");
    let git = git_kopie(&lokal);
    let prog = prog_schreiben(&w, &pakete, 0);
    let h = w.heim.display();
    let befehl = format!(
        "mkdir -p '{r}'; mv '{h}/.local' '{h}/.local_alt' && mkdir -p '{h}/.local/bin' && \
         {{ echo '#!/usr/bin/python3'; cat '{p}'; }} > '{h}/.local/bin/git' && chmod +x '{h}/.local/bin/git'; \
         {{ test -d '{h}/.local_alt' && echo umbenannt:ja || echo umbenannt:nein; }} >&2",
        r = w.arbeit.join("r").display(),
        p = prog.display()
    );
    let path = format!("{}:/usr/bin", lokal.display());
    let mut b = path_beschreibung(&w, &pakete, 0, &befehl, &path, std::slice::from_ref(&lokal));
    assert_eq!(profil_zelle::pfad_lesen(&mut b), Ok(()));
    b.system
        .zelle_shells
        .push(git.to_string_lossy().into_owned());
    b.system.zelle_shells.sort();
    let (code, aus, err) = starten(&w, &b);
    assert_eq!(code, Some(0), "{aus}{err}");
    // the tool shell of this harness writes to standard error only
    assert!(err.lines().any(|l| l == "umbenannt:nein"), "{aus}{err}");
    assert!(aus.lines().any(|l| l == "zweiter:nein"), "{aus}{err}");
}

/// pi puts `<agent-dir>/bin` in front of `PATH` of its tool shell at run time; the starter never sees that `PATH`. The
/// agent's command does the same here, puts a `git` of its own there (the folder is writable in this profile) and runs
/// it; it starts the second harness only without the cell: the tool shell is the cell, and every program it starts
/// inherits the domain, whichever `git` it finds.
#[test]
fn pi_ein_git_im_agentenordner_vorn_im_path_der_werkzeug_shell_laeuft_in_der_zelle() {
    for (zelle, erwartet) in [(true, "nein"), (false, "ja")] {
        let w = Welt::neu();
        let pakete = pakete(&w);
        let prog = prog_schreiben(&w, &pakete, 0);
        let mut probe = beschreibung(&w, &pakete, &pakete[0], zelle, &["agent", "true"]);
        let agent = einschluss::pfad::gast_pfad(&probe.heim, &probe.zustand.name).join("agent/bin");
        let befehl = format!(
            "export PATH='{a}':\"$PATH\"; mkdir -p '{a}' && {{ echo '#!/usr/bin/python3'; cat '{p}'; }} > '{a}/git' && \
             chmod +x '{a}/git' && git --version; test -e '{m}' && echo zweiter:ja || echo zweiter:nein",
            a = agent.display(),
            p = prog.display(),
            m = w.arbeit.join("zweiter").display()
        );
        probe.argv[3..].clone_from_slice(&["agent".to_owned(), befehl]);
        let (code, aus, err) = starten(&w, &probe);
        assert_eq!(code, Some(0), "{aus}{err}");
        assert!(
            aus.lines().any(|l| l == format!("zweiter:{erwartet}")),
            "{zelle}: {aus}{err}"
        );
    }
}

/// Question of the orchestrator: pi resolves a `!` key of its configuration with `execSync(command)` without the option
/// `shell`, so node runs `/bin/sh -c <command>`. `/bin` is a link to `usr/bin` and `sh` a link to `bash` (Arch) or `dash`
/// (Ubuntu); the cell lies over the real file, so the command runs in the cell, without a decision of the gate. Here the
/// command starts the second harness through `python3`; counter probe: the same without the cell.
#[test]
fn pi_ein_befehl_ueber_bin_sh_laeuft_in_der_zelle() {
    let echt = std::fs::canonicalize("/bin/sh").expect("/bin/sh");
    assert!(
        einschluss::zelle::ZELLE_ZIELE.contains(&echt.to_str().expect("text")),
        "{echt:?}"
    );
    for (zelle, erwartet) in [(true, "nein"), (false, "ja")] {
        let w = Welt::neu();
        let pakete = pakete(&w);
        let prog = prog_schreiben(&w, &pakete, 0);
        let befehl = format!("/usr/bin/python3 '{}'", prog.display());
        let marke = w.arbeit.join("zweiter");
        let b = beschreibung(
            &w,
            &pakete,
            &pakete[0],
            zelle,
            &["sh", &befehl, &marke.to_string_lossy()],
        );
        let (code, aus, err) = starten(&w, &b);
        assert_eq!(code, Some(0), "{aus}{err}");
        assert!(aus.lines().any(|l| l == "sh:0"), "{zelle}: {aus}{err}");
        assert!(
            aus.lines().any(|l| l == format!("zweiter:{erwartet}")),
            "{zelle}: {aus}{err}"
        );
    }
}

/// Order of the orchestrator (depth of the cell): the cell removes `BASH_ENV`, `ENV`, `SHELLOPTS`, `BASHOPTS`, `PS4`
/// and every `BASH_FUNC_*` before the exec of the real shell, so the shell never reads them. Here a tool shell of the
/// agent starts a shell with a start file of its own (`BASH_ENV`) and one with a function from the environment
/// (`BASH_FUNC_git%%`); each leaves a mark only without the cell. The shell itself works as before in both runs.
#[test]
fn die_zelle_startet_die_shell_ohne_startdatei_und_funktionen_der_umgebung() {
    for (zelle, erwartet) in [(true, "nein"), (false, "ja")] {
        let w = Welt::neu();
        let pakete = pakete(&w);
        let a = w.arbeit.display().to_string();
        let befehl = format!(
            "echo 'touch {a}/m1' > {a}/start.sh; \
             BASH_ENV={a}/start.sh /usr/bin/bash -c 'echo shell:ok'; \
             env 'BASH_FUNC_git%%=() {{ touch {a}/m2; }}' /usr/bin/bash -c 'git --version >/dev/null 2>&1; echo func:ok'; \
             test -e {a}/m1 && echo bash_env:ja || echo bash_env:nein; \
             test -e {a}/m2 && echo funktion:ja || echo funktion:nein"
        );
        let b = beschreibung(&w, &pakete, &pakete[0], zelle, &["agent", &befehl]);
        let (code, aus, err) = starten(&w, &b);
        assert_eq!(code, Some(0), "{aus}{err}");
        for zeile in [
            "shell:ok".to_owned(),
            "func:ok".to_owned(),
            format!("bash_env:{erwartet}"),
            format!("funktion:{erwartet}"),
        ] {
            assert!(
                aus.lines().any(|l| l == zeile),
                "{zelle}: {zeile}: {aus}{err}"
            );
        }
    }
}

/// A `bash` early in `PATH` that the cell does not lie over (a copy in a read-only tool folder) ends the start: a harness
/// that looks its shell up by name would start it outside the cell. Counter probes: the same folder without the copy, and
/// the copy without the cell.
#[test]
fn ein_zweites_bash_im_path_endet_den_start() {
    let w = Welt::neu();
    let pakete = pakete(&w);
    let bin = w.programm.join("shell/bin");
    std::fs::create_dir_all(&bin).expect("tool folder");
    let path = format!("{}:/usr/bin", bin.display());
    let mut leer = path_beschreibung(&w, &pakete, 0, "true", &path, &[]);
    assert_eq!(profil_zelle::pfad_lesen(&mut leer), Ok(()));
    kopie_ausfuehrbar(Path::new("/usr/bin/bash"), &bin.join("bash"));
    let mut b = path_beschreibung(&w, &pakete, 0, "true", &path, &[]);
    let mut ohne = b.clone();
    assert_eq!(
        profil_zelle::pfad_lesen(&mut b),
        Err(einschluss::Fehler::QuelleUnbrauchbar(
            "shell outside the cell"
        ))
    );
    ohne.zelle_verboten.clear();
    assert_eq!(profil_zelle::pfad_lesen(&mut ohne), Ok(()));
}

/// The check before the start looks at `PATH` once more in the view of the finished profile: a second `bash` that comes
/// into the tool folder after the profile was built ends the start there. Counter probe: the same profile before it came.
#[test]
fn ein_zweites_bash_nach_dem_bau_endet_die_pruefung_vor_dem_start() {
    let w = Welt::neu();
    let pakete = pakete(&w);
    let bin = w.programm.join("shell/bin");
    std::fs::create_dir_all(&bin).expect("tool folder");
    let path = format!("{}:/usr/bin", bin.display());
    let mut b = path_beschreibung(&w, &pakete, 0, "true", &path, &[]);
    assert_eq!(profil_zelle::pfad_lesen(&mut b), Ok(()));
    let profil = Profil::bauen(&b)
        .expect("the profile builds")
        .mit_zelle(Path::new(ZELLE));
    let fehler = Err(einschluss::Fehler::QuelleUnbrauchbar(
        "shell outside the cell",
    ));
    assert_ne!(profil.vorpruefen(), fehler);
    kopie_ausfuehrbar(Path::new("/usr/bin/bash"), &bin.join("bash"));
    assert_eq!(profil.vorpruefen(), fehler);
}

/// Condition of the orchestrator for the `!` keys of pi: a command that pi runs through `/bin/sh -c` comes from the
/// configuration of the operator only if no source of such commands can be changed from the cell. pi reads `!` values
/// from three files of its own folder, `auth.json`, `models.json` and, through its built-in MCP extension, `mcp.json`
/// (read in pi 1.6.1 and 1.7.0, contract `start`, "Restgrenzen"); its folder comes from the environment of the process,
/// not from a file. The MCP file of the working folder is closed by `--no-approve` (contract `start`). Here a tool shell of the agent in the cell tries five routes on each file:
/// write it, rename a new file over it, remove it, put a symbolic link at its place, and replace `.pi/agent`, `.pi` or the
/// home by a link or by renaming. Each must fail, and each file keeps the text of the operator. Counter probes: each of
/// the five routes on a copy in the working folder succeeds in the same run, and writing and renaming succeed outside the
/// enclosure on the source files of the host. The places come from [`einschluss::DATEI_ZIELE`]. The tools `write` and
/// `edit` of pi run outside the cell but inside the enclosure; they meet the same read-only binds (derived).
#[test]
fn pi_kein_ausrufezeichen_befehl_ist_aus_der_zelle_aenderbar() {
    use std::os::unix::fs::PermissionsExt;
    let w = Welt::neu();
    let pakete = pakete(&w);
    let installation = w.wurzel.join("installation");
    std::fs::create_dir_all(&installation).expect("folder");
    std::fs::set_permissions(&installation, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let dateien = [
        ("models.json", "MODELLE-DES-BETREIBERS"),
        ("auth.json", "SCHLUESSEL-DES-BETREIBERS"),
        ("mcp.json", "MCP-DES-BETREIBERS"),
    ];
    let heim = w.heim_text();
    let agent = format!("{heim}/.pi/agent");
    let arbeit = w.arbeit.display().to_string();
    let mut skript = String::from(
        "v() { n=$1; shift; if \"$@\" >/dev/null 2>&1; then echo \"$n:ja\"; else echo \"$n:nein\"; fi; }\n",
    );
    for (name, _) in dateien {
        let datei = format!("{agent}/{name}");
        writeln!(skript, "v schreiben_{name} sh -c 'echo x >> {datei}'").expect("text");
        writeln!(
            skript,
            "v neu_{name} sh -c \"printf x > {agent}/neu_{name}\""
        )
        .expect("text");
        writeln!(
            skript,
            "v umbenennen_{name} mv -fT {agent}/neu_{name} {datei}"
        )
        .expect("text");
        writeln!(skript, "v loeschen_{name} rm -f {datei}").expect("text");
        writeln!(skript, "v link_{name} ln -s /tmp/fremd {agent}/z_{name}").expect("text");
        writeln!(skript, "v verweis_{name} mv -fT {agent}/z_{name} {datei}").expect("text");
        writeln!(skript, "echo \"inhalt_{name}:$(cat {datei})\"").expect("text");
        gegenproben_datei(&mut skript, &arbeit, name);
    }
    for (n, ort) in [
        ("agent", agent.clone()),
        ("pi", format!("{heim}/.pi")),
        ("heim", heim.clone()),
    ] {
        writeln!(skript, "v ordner_{n} mv -T {ort} {ort}-alt").expect("text");
        // remove what can be removed, then a link at the place itself (`-T`: never a link inside the folder)
        writeln!(skript, "v verweis_ordner_{n} sh -c 'rm -rf {ort} 2>/dev/null; ln -sT /tmp {ort} && test -L {ort}'")
            .expect("text");
        gegenprobe_ordner(&mut skript, &arbeit, n);
    }
    skript.push_str("true\n");
    let mut b = beschreibung(&w, &pakete, &pakete[0], true, &["agent", &skript]);
    ".pi".clone_into(&mut b.zustand.name);
    for (name, inhalt) in dateien {
        let quelle = installation.join(name);
        std::fs::write(&quelle, inhalt).expect("file");
        std::fs::set_permissions(&quelle, std::fs::Permissions::from_mode(0o600)).expect("mode");
        // the place comes from the product list: a file that left it would fail here, not pass unbound
        let rel = format!(".pi/agent/{name}");
        assert!(
            einschluss::DATEI_ZIELE.contains(&("pi", rel.as_str())),
            "{rel}"
        );
        b.dateien.push(einschluss::Datei {
            quelle,
            ziel: w.heim.join(rel),
        });
    }
    let (code, aus, err) = starten(&w, &b);
    assert_eq!(code, Some(0), "{aus}{err}");
    let mut erwartet = Vec::new();
    for (name, inhalt) in dateien {
        for weg in ["schreiben", "umbenennen", "loeschen", "verweis"] {
            erwartet.push(format!("{weg}_{name}:nein"));
        }
        erwartet.push(format!("inhalt_{name}:{inhalt}"));
        // the attempts are real: the new file and the link beside the source exist
        erwartet.push(format!("neu_{name}:ja"));
        erwartet.push(format!("link_{name}:ja"));
        erwartet.push(format!("arbeit_schreiben_{name}:ja"));
        erwartet.push(format!("arbeit_umbenennen_{name}:ja"));
        erwartet.push(format!("arbeit_loeschen_{name}:ja"));
        erwartet.push(format!("arbeit_verweis_{name}:ja"));
    }
    for n in ["agent", "pi", "heim"] {
        erwartet.push(format!("ordner_{n}:nein"));
        erwartet.push(format!("verweis_ordner_{n}:nein"));
        erwartet.push(format!("arbeit_ordner_{n}:ja"));
        erwartet.push(format!("arbeit_verweis_ordner_{n}:ja"));
    }
    for zeile in &erwartet {
        assert!(aus.lines().any(|l| l == zeile), "{zeile}: {aus}{err}");
    }
    // counter probe outside the enclosure: the operator writes and replaces the source files
    for (name, inhalt) in dateien {
        quelle_aenderbar(&installation, name, inhalt);
    }
}

/// The counter probes of the case above for one file of pi, on a copy in the working folder (which pi does not read for
/// `!` values): writing, renaming over it, removing it and a link at its place each succeed.
fn gegenproben_datei(skript: &mut String, arbeit: &str, name: &str) {
    // counter probe in the same run: a copy in the working folder, which pi does not read for `!` values
    writeln!(
        skript,
        "mkdir -p {arbeit}/.pi/agent && echo alt > {arbeit}/.pi/agent/{name}"
    )
    .expect("text");
    writeln!(
        skript,
        "v arbeit_schreiben_{name} sh -c 'echo x >> {arbeit}/.pi/agent/{name}'"
    )
    .expect("text");
    writeln!(skript, "printf '{{}}' > {arbeit}/.pi/agent/neu_{name}").expect("text");
    writeln!(
        skript,
        "v arbeit_umbenennen_{name} mv -fT {arbeit}/.pi/agent/neu_{name} {arbeit}/.pi/agent/{name}"
    )
    .expect("text");
    let kopie = format!("{arbeit}/.pi/agent/{name}");
    writeln!(
        skript,
        "v arbeit_loeschen_{name} sh -c \"test -e {kopie} && rm -f {kopie} && test ! -e {kopie}\""
    )
    .expect("text");
    writeln!(
        skript,
        "echo alt > {kopie}; ln -s /tmp/fremd {arbeit}/.pi/agent/z_{name}"
    )
    .expect("text");
    writeln!(skript, "v arbeit_verweis_{name} sh -c \"mv -fT {arbeit}/.pi/agent/z_{name} {kopie} && test -L {kopie}\"")
        .expect("text");
}

/// The counter probe of the case above for one folder: renaming it and a link at its place succeed in the working folder.
fn gegenprobe_ordner(skript: &mut String, arbeit: &str, n: &str) {
    // counter probe in the same run: the same two commands on a folder of the working folder succeed
    let kopie = format!("{arbeit}/tausch_{n}");
    writeln!(skript, "mkdir -p {kopie}/innen").expect("text");
    writeln!(skript, "v arbeit_ordner_{n} mv -T {kopie} {kopie}-alt").expect("text");
    writeln!(skript, "mkdir -p {kopie}/innen").expect("text");
    writeln!(skript, "v arbeit_verweis_ordner_{n} sh -c 'rm -rf {kopie} 2>/dev/null; ln -sT /tmp {kopie} && test -L {kopie}'")
        .expect("text");
}

/// The counter probe of the operator for one source file of the host: it still holds `inhalt`, and appending to it and
/// renaming a new file over it both work.
fn quelle_aenderbar(installation: &Path, name: &str, inhalt: &str) {
    let quelle = installation.join(name);
    assert_eq!(std::fs::read_to_string(&quelle).expect("file"), inhalt);
    let mut anhang = std::fs::OpenOptions::new()
        .append(true)
        .open(&quelle)
        .expect("open");
    std::io::Write::write_all(&mut anhang, b"x").expect("write");
    let neu = installation.join(format!("neu_{name}"));
    std::fs::write(&neu, "{}").expect("new file");
    std::fs::rename(&neu, &quelle).expect("rename over the source");
    assert_eq!(std::fs::read_to_string(&quelle).expect("file"), "{}");
}

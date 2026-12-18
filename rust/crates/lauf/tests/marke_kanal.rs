//! The channel of the mark of the shell of `pi` (contract 1, addendum "Kanal der Marke", `rust/spec/start/marke-kanal.md`)
//! inside a real enclosure (`/usr/bin/bwrap`, test build) with the real node of the host, the real shell of the gate and
//! the real preloader. `pi` is a stand-in in node: in the pre-run it starts two children before it loads the shell, a
//! shell (`/usr/bin/sh`) that reports its descriptors, the variables and what a read of `/proc/1/fd/8` gives, and a node
//! child that reports the variables and whether it loaded the preloader. Then it loads the shell, as pi does. The
//! reports go into the working folder of the session (`marke-bericht.txt`).
//!
//! The cases need a host where `bwrap` may make a user namespace and where `/usr/bin/node` runs.

#![cfg(all(feature = "pruefbau", target_os = "linux"))]
#![allow(clippy::print_stderr)]

mod gemeinsam;
mod vorbau;

use std::path::{Path, PathBuf};
use std::process::Command;

use gemeinsam::{Welt, datei, kopie};

/// The stand-in of `pi` in node. Without `--list-models` (the start after the pre-run) it ends with 0. In the pre-run
/// it reports whether the preloader ran before it, starts the two children (see the module) and loads the shell named
/// after the first `-e`. With the file `pi.modus` next to it saying `vorher_abholen` it fetches the value before the
/// shell, as code of pi before the shell could. It also reports what its own descriptor 8 names before and after the
/// shell (`pi fd8 vorher`, `pi fd8 nachher`, `-` for none): node hands no descriptor above 2 to the children of
/// `child_process`, so only pi itself shows whether the channel is open. An ES module, as pi is one: the package of pi in the world carries a
/// `package.json` with `"type": "module"` (`Welt::pi_paket_schreiben`), so node reads this file as a module.
const PI_NODE: &str = r#"#!/usr/bin/node
import fs from "node:fs";
import { execFileSync } from "node:child_process";
const hier = new URL(".", import.meta.url).pathname;
const bericht = process.cwd() + "/marke-bericht.txt";
const zeile = (t) => fs.appendFileSync(bericht, t + "\n");
if (!process.argv.includes("--list-models")) process.exit(0);
const holen = globalThis[Symbol.for("wb.gate.marke")];
zeile("pi vorlader=" + typeof holen);
const fd8 = () => { try { return fs.readlinkSync("/proc/self/fd/8"); } catch { return "-"; } };
zeile("pi fd8 vorher " + fd8());
const SH ='for f in /proc/$$/fd/*; do printf "sh fd %s " "${f##*/}"; /usr/bin/readlink "$f" 2>/dev/null || echo; done; printf "sh env kanal=%s marke=%s node_options=%s\\n" "${WB_GATE_KANAL--}" "${WB_GATE_MARKE--}" "${NODE_OPTIONS--}"; printf "sh proc1 %s\\n" "$(/usr/bin/timeout 5 /usr/bin/head -c 64 /proc/1/fd/8 2>/dev/null | /usr/bin/od -An -v -tx1 | /usr/bin/tr -d " \\n")"';
zeile(execFileSync("/usr/bin/sh", ["-c", SH], { encoding: "utf8" }).trimEnd());
const NODE = 'const e = (n) => process.env[n] === undefined ? "-" : process.env[n]; process.stdout.write("node env kanal=" + e("WB_GATE_KANAL") + " marke=" + e("WB_GATE_MARKE") + " node_options=" + e("NODE_OPTIONS") + " vorlader=" + typeof globalThis[Symbol.for("wb.gate.marke")]);';
zeile(execFileSync("/usr/bin/node", ["-e", NODE], { encoding: "utf8" }).trimEnd());
const modus = fs.existsSync(hier + "pi.modus") ? fs.readFileSync(hier + "pi.modus", "utf8").trim() : "";
if (modus === "vorher_abholen" && typeof holen === "function") zeile("pi vorher_abgeholt " + (holen() === null ? "nichts" : "wert"));
const i = process.argv.indexOf("-e");
import(process.argv[i + 1]).then(() => { zeile("pi huelle_geladen"); zeile("pi fd8 nachher " + fd8()); zeile("pi fd2 " + (() => { try { fs.fstatSync(2); return "offen"; } catch { return "zu"; } })()); zeile(execFileSync("/usr/bin/sh", ["-c", SH], { encoding: "utf8" }).trimEnd().replace(/^/gm, "nach ")); }, (e) => { zeile("pi ladefehler " + e.message); process.exit(1); });
"#;

/// The stand-in of `pi` that bypasses the preloader: a shell script that starts the node stand-in (`pi-node` next to it)
/// without `NODE_OPTIONS`, so node never loads the preloader, while the variable of the channel and descriptor 8 stay.
const PI_OHNE_VORLADER: &str = r#"#!/bin/sh
exec /usr/bin/env -u NODE_OPTIONS /usr/bin/node "$(/usr/bin/dirname "$0")/pi-node" "$@"
"#;

/// As [`PI_OHNE_VORLADER`], with `WB_GATE_KANAL=2`: a wrong value of the channel that names the standard error of node.
const PI_OHNE_VORLADER_KANAL_2: &str = r#"#!/bin/sh
exec /usr/bin/env -u NODE_OPTIONS WB_GATE_KANAL=2 /usr/bin/node "$(/usr/bin/dirname "$0")/pi-node" "$@"
"#;

/// The counter probe of the stand-in: `pi` as a shell script, so node and the preloader never run. Its child inherits
/// what the start hands to `pi`.
const PI_SH: &str = r#"#!/bin/sh
for a in "$@"; do [ "$a" = --list-models ] && v=1; done
[ -n "$v" ] || exit 0
b="$PWD/marke-bericht.txt"
echo "pi vorlader=keiner" >> "$b"
/usr/bin/sh -c 'for f in /proc/$$/fd/*; do printf "sh fd %s " "${f##*/}"; /usr/bin/readlink "$f" 2>/dev/null || echo; done; printf "sh env kanal=%s marke=%s node_options=%s\n" "${WB_GATE_KANAL--}" "${WB_GATE_MARKE--}" "${NODE_OPTIONS--}"; printf "sh kanal_lesbar %s\n" "$(/usr/bin/timeout 5 /usr/bin/head -c 64 /proc/self/fd/8 2>/dev/null | /usr/bin/wc -c)"' >> "$b"
exit 0
"#;

fn bwrap_und_node_gehen() -> bool {
    let bwrap = Command::new("/usr/bin/bwrap")
        .args([
            "--unshare-user",
            "--unshare-net",
            "--ro-bind",
            "/",
            "/",
            "--",
            "/usr/bin/true",
        ])
        .env_clear()
        .status()
        .is_ok_and(|s| s.success());
    let node = Command::new("/usr/bin/node")
        .args(["-e", "0"])
        .env_clear()
        .status()
        .is_ok_and(|s| s.success());
    bwrap && node
}

fn huellen() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../huellen/pi")
}

/// A world with the real `bwrap`, the real forwarder, and the gate inside the program folder (`<bin>/gate`), so the
/// enclosure sees the real shell and the real preloader as pi in the installation sees them below `/usr`. `pi` is the
/// stand-in `pi_text`.
fn welt(pi_text: &str) -> Welt {
    assert!(
        bwrap_und_node_gehen(),
        "bwrap cannot make a user namespace or /usr/bin/node does not run on this host"
    );
    let mut w = Welt::neu();
    w.bwrap = None;
    kopie(
        &vorbau::weiter(gemeinsam::LAUF).to_string_lossy(),
        &w.bin.join("einschluss-weiter"),
    );
    let gate = w.bin.join("gate");
    std::fs::create_dir_all(gate.join("pi")).expect("folder");
    std::fs::create_dir_all(gate.join("opencode")).expect("folder");
    for name in ["werkbank-gate", "policy.json", "opencode/wb-gate.js"] {
        let inhalt = std::fs::read(w.gate.join(name)).expect("file of the gate");
        let modus = if name == "werkbank-gate" {
            0o755
        } else {
            0o644
        };
        datei(&gate.join(name), &inhalt, modus);
    }
    let huelle = std::fs::read(huellen().join("wb-gate.js")).expect("the shell of the package");
    datei(&gate.join("pi/wb-gate.js"), &huelle, 0o644);
    let vorlader = std::fs::read(huellen().join("wb-gate-vorlader.cjs"))
        .expect("the preloader of the package");
    datei(&gate.join("pi/wb-gate-vorlader.cjs"), &vorlader, 0o644);
    w.pi_sha256 = formate::kette::sha256_hex(&huelle);
    w.gate = gate;
    // a stand-in in shell reaches the shell through `env` (`Welt::pi_shell`); the node stand-in is the program of pi
    if pi_text.starts_with("#!/bin/sh\n") {
        w.pi_shell(pi_text);
    } else {
        datei(&w.bin.join("pi"), pi_text.as_bytes(), 0o755);
    }
    w
}

fn bericht(w: &Welt) -> String {
    std::fs::read_to_string(w.wurzel.join("home/beispiel/projekt/marke-bericht.txt"))
        .unwrap_or_default()
}

fn zeile<'a>(text: &'a str, anfang: &str) -> Option<&'a str> {
    text.lines().find(|z| z.starts_with(anfang))
}

/// Whether the bytes given in hex (`od -tx1` without spaces) carry no value of a mark: no run of 32 lower case hex
/// characters anywhere in them. Bytes that are no hex text at all carry none.
fn keine_marke(hex: &str) -> bool {
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .filter_map(|i| hex.get(2 * i..2 * i + 2))
        .filter_map(|p| u8::from_str_radix(p, 16).ok())
        .collect();
    let mut lauf = 0;
    for b in bytes {
        lauf = if b.is_ascii_digit() || (b'a'..=b'f').contains(&b) {
            lauf + 1
        } else {
            0
        };
        if lauf >= 32 {
            return false;
        }
    }
    true
}

#[test]
fn a_content_is_a_mark_only_with_32_lower_hex_characters_in_a_row() {
    let wert = "0123456789abcdef0123456789abcdef";
    let hex = |s: &str| {
        use std::fmt::Write as _;
        s.bytes().fold(String::new(), |mut a, b| {
            let _ = write!(a, "{b:02x}");
            a
        })
    };
    assert!(!keine_marke(&hex(wert)));
    assert!(!keine_marke(&hex(&format!("x{wert}y"))));
    assert!(keine_marke(""), "0 bytes");
    assert!(keine_marke(&hex(&wert[..31])), "31 characters");
    assert!(keine_marke(&hex(&wert.to_uppercase())), "upper case");
    assert!(keine_marke(&hex("\u{0}\u{1}abc")), "another content");
}

/// The descriptors the shell child reports above 2 (0, 1 and 2 are its pipes of `execFileSync`). A line without a
/// target is the descriptor of the listing of `/proc/$$/fd` itself, closed by the time `readlink` runs.
fn hohe_deskriptoren(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|z| z.starts_with("sh fd ") && z.split_whitespace().nth(3).is_some())
        .filter(|z| {
            z.split_whitespace()
                .nth(2)
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|n| n > 2)
        })
        .collect()
}

/// What descriptor 8 of pi itself names `wann` (`vorher`: before the shell, `nachher`: after it), `-` for nothing.
fn fd8_von<'a>(text: &'a str, wann: &str) -> &'a str {
    let anfang = format!("pi fd8 {wann} ");
    zeile(text, &anfang)
        .and_then(|z| z.strip_prefix(anfang.as_str()))
        .unwrap_or_else(|| panic!("no line {anfang}: {text}"))
}

/// The lines of the shell child started after the shell (`nach ` in front), without that prefix.
fn nach_der_huelle(text: &str) -> String {
    text.lines()
        .filter_map(|z| z.strip_prefix("nach "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Mandatory case: when pi starts a child before it loads the shell, the child gets neither the read end nor a
/// variable; a read of the copy in process 1 (`/proc/1/fd/8`) gives 0 bytes or nothing, and never blocks; a node child
/// does not load the preloader. The pre-run then passes with the value, and the start ends with 0.
#[test]
fn a_child_of_pi_before_the_shell_gets_neither_the_read_end_nor_a_variable() {
    let w = welt(PI_NODE);
    let lauf = w.lauf(&w.lokal(), &[]);
    let b = bericht(&w);
    eprintln!("report:\n{b}");
    assert_eq!(lauf.exit(), Some(0), "{}{b}", lauf.stderr());
    assert_eq!(
        zeile(&b, "pi vorlader="),
        Some("pi vorlader=function"),
        "{b}"
    );
    // the preloader closed descriptor 8 before pi ran: whatever the number names by then, it is no pipe
    assert!(!fd8_von(&b, "vorher").starts_with("pipe:"), "{b}");
    assert!(hohe_deskriptoren(&b).is_empty(), "{b}");
    assert_eq!(
        zeile(&b, "sh env "),
        Some("sh env kanal=- marke=- node_options=-"),
        "{b}"
    );
    // the copy in process 1: the child must not get the 32 bytes of the mark; an error, 0 bytes or another content all
    // pass (a number of a closed descriptor may name another object by then), so the check is on the content
    let proc1 = zeile(&b, "sh proc1").expect("line of process 1");
    assert!(
        keine_marke(proc1.trim_start_matches("sh proc1").trim()),
        "{b}"
    );
    assert_eq!(
        zeile(&b, "node env "),
        Some("node env kanal=- marke=- node_options=- vorlader=undefined"),
        "{b}"
    );
    assert_eq!(
        zeile(&b, "pi huelle_geladen"),
        Some("pi huelle_geladen"),
        "{b}"
    );
}

/// Counter probe of the mandatory case: without the preloader (pi as a shell script) the child inherits the read end
/// on descriptor 8 and the variables, and reads the 32 bytes of the value. The pre-run has no mark, and the start ends
/// with `lauf.harness_fehlt`.
#[test]
fn counter_probe_without_the_preloader_the_child_inherits_the_channel_and_the_variables() {
    let w = welt(PI_SH);
    let lauf = w.lauf(&w.lokal(), &[]);
    let b = bericht(&w);
    eprintln!("report:\n{b}");
    assert_eq!(lauf.exit(), Some(69), "{}{b}", lauf.stderr());
    assert!(
        lauf.stderr().contains("lauf.harness_fehlt"),
        "{}",
        lauf.stderr()
    );
    assert!(
        hohe_deskriptoren(&b)
            .iter()
            .any(|z| z.starts_with("sh fd 8 pipe:")),
        "{b}"
    );
    let env = zeile(&b, "sh env ").unwrap_or_default();
    assert!(
        env.starts_with("sh env kanal=8 marke=- node_options=--require "),
        "{b}"
    );
    assert_eq!(
        zeile(&b, "sh kanal_lesbar "),
        Some("sh kanal_lesbar 32"),
        "{b}"
    );
}

/// Addition 1 of the contract (section 5): did the preloader not run, the shell closes the channel unread and writes
/// no line, so the start ends with `lauf.harness_fehlt`. A child started after the shell gets neither descriptor 8 nor a
/// variable. The counter probe lies in the same run: before the shell pi itself still holds the pipe on descriptor 8 and
/// a child sees `WB_GATE_KANAL=8`, so the bypass really left the channel open, and only the shell closed it.
#[test]
fn without_the_preloader_the_shell_closes_the_channel_and_the_start_ends() {
    let w = welt(PI_OHNE_VORLADER);
    datei(&w.bin.join("pi-node"), PI_NODE.as_bytes(), 0o755);
    let lauf = w.lauf(&w.lokal(), &[]);
    let b = bericht(&w);
    eprintln!("report:\n{b}");
    assert_eq!(
        zeile(&b, "pi vorlader="),
        Some("pi vorlader=undefined"),
        "{b}"
    );
    let vorher = fd8_von(&b, "vorher");
    assert!(
        vorher.starts_with("pipe:"),
        "before the shell pi holds the channel: {b}"
    );
    assert_ne!(
        fd8_von(&b, "nachher"),
        vorher,
        "the shell closed the channel: {b}"
    );
    assert_eq!(
        zeile(&b, "sh env "),
        Some("sh env kanal=8 marke=- node_options=-"),
        "{b}"
    );
    assert_eq!(
        zeile(&b, "pi huelle_geladen"),
        Some("pi huelle_geladen"),
        "{b}"
    );
    let nach = nach_der_huelle(&b);
    assert!(nach.contains("sh env "), "a child after the shell ran: {b}");
    assert!(hohe_deskriptoren(&nach).is_empty(), "after the shell: {b}");
    assert_eq!(
        zeile(&nach, "sh env "),
        Some("sh env kanal=- marke=- node_options=-"),
        "{b}"
    );
    assert_eq!(lauf.exit(), Some(69), "{}{b}", lauf.stderr());
    assert!(
        lauf.stderr().contains("lauf.harness_fehlt"),
        "{}",
        lauf.stderr()
    );
}

/// Addition 1 closes only descriptor 8: with a wrong value of the channel (`WB_GATE_KANAL=2`, the standard error of node)
/// and no preloader the shell closes nothing and only removes the variables. Standard error of pi stays open, descriptor 8
/// stays as it was, no line, start 69. With the earlier rule (any decimal number) the shell would have closed descriptor 2:
/// the line `pi fd2 offen` tells the two apart.
#[test]
fn without_the_preloader_the_shell_closes_only_descriptor_8() {
    let w = welt(PI_OHNE_VORLADER_KANAL_2);
    datei(&w.bin.join("pi-node"), PI_NODE.as_bytes(), 0o755);
    let lauf = w.lauf(&w.lokal(), &[]);
    let b = bericht(&w);
    eprintln!("report:\n{b}");
    assert_eq!(
        zeile(&b, "sh env "),
        Some("sh env kanal=2 marke=- node_options=-"),
        "{b}"
    );
    assert_eq!(
        zeile(&b, "pi huelle_geladen"),
        Some("pi huelle_geladen"),
        "{b}"
    );
    assert_eq!(zeile(&b, "pi fd2 "), Some("pi fd2 offen"), "{b}");
    let nach = nach_der_huelle(&b);
    assert_eq!(
        zeile(&nach, "sh env "),
        Some("sh env kanal=- marke=- node_options=-"),
        "{b}"
    );
    let vorher = fd8_von(&b, "vorher");
    assert!(vorher.starts_with("pipe:"), "{b}");
    assert_eq!(
        fd8_von(&b, "nachher"),
        vorher,
        "descriptor 8 stays as it was: {b}"
    );
    assert_eq!(lauf.exit(), Some(69), "{}{b}", lauf.stderr());
    assert!(
        lauf.stderr().contains("lauf.harness_fehlt"),
        "{}",
        lauf.stderr()
    );
}

/// Condition 4: the value can be fetched once. Code of pi that fetches it before the shell leaves the shell without a
/// value: no mark, and the start ends with `lauf.harness_fehlt`. The control is the mandatory case above (start 0).
#[test]
fn a_value_fetched_before_the_shell_leaves_no_mark_and_the_start_ends() {
    let w = welt(PI_NODE);
    datei(&w.pi_ordner().join("pi.modus"), b"vorher_abholen\n", 0o644);
    let lauf = w.lauf(&w.lokal(), &[]);
    let b = bericht(&w);
    eprintln!("report:\n{b}");
    assert_eq!(
        zeile(&b, "pi vorher_abgeholt "),
        Some("pi vorher_abgeholt wert"),
        "{b}"
    );
    assert_eq!(lauf.exit(), Some(69), "{}{b}", lauf.stderr());
    assert!(
        lauf.stderr().contains("lauf.harness_fehlt"),
        "{}",
        lauf.stderr()
    );
}

/// Condition 1: `NODE_OPTIONS` of the caller never reaches the enclosure. A foreign `--require` in the environment of
/// "Lauf starten" does not run in the pre-run (the start ends with 0 and the foreign file leaves no trace); the profile
/// sets the only value. The counter probe is the same file run by node outside: it leaves its trace.
#[test]
fn node_options_of_the_caller_with_a_foreign_require_does_not_run() {
    let w = welt(PI_NODE);
    let spur = w.wurzel.join("fremd-gelaufen");
    let fremd = w.wurzel.join("fremd.cjs");
    datei(
        &fremd,
        format!(
            "require(\"node:fs\").writeFileSync({:?}, \"ja\");\n",
            spur.to_string_lossy()
        )
        .as_bytes(),
        0o644,
    );
    let wert = format!("--require {}", fremd.to_string_lossy());
    let lauf = w.lauf(&w.lokal(), &[("NODE_OPTIONS".to_owned(), wert.clone())]);
    assert_eq!(lauf.exit(), Some(0), "{}", lauf.stderr());
    assert!(!spur.exists(), "the foreign preloader ran");
    let aussen = Command::new("/usr/bin/node")
        .args(["-e", "0"])
        .env_clear()
        .env("NODE_OPTIONS", &wert)
        .status()
        .expect("node");
    assert!(aussen.success());
    assert!(
        spur.exists(),
        "counter probe: node outside loads the foreign file"
    );
}

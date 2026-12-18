use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{
    fassung_lesen, kopf_lesen, pi_argv_ungeprueft, zelle_form_ungemessen, zelle_paketwurzel,
    zelle_verboten,
};

/// A folder with no names: no platform package beside a root.
#[allow(clippy::unnecessary_wraps)]
fn leer(_: &Path) -> Option<Vec<OsString>> {
    Some(Vec::new())
}

/// The name and a read version of each package of pi ([`super::ZELLE_FASSUNGEN`]): the name is the scope and the
/// folder of the root.
fn gelesen(wurzel: &Path) -> Option<(String, String)> {
    let teile: Vec<_> = wurzel.components().rev().take(2).collect();
    let name = format!(
        "{}/{}",
        teile.get(1)?.as_os_str().to_string_lossy(),
        teile.first()?.as_os_str().to_string_lossy()
    );
    let fassung = if name == "@mariozechner/pi-coding-agent" {
        "0.73.1"
    } else {
        "1.7.0"
    };
    Some((name, fassung.to_owned()))
}

fn wurzel(p: &str) -> Option<PathBuf> {
    zelle_paketwurzel(Path::new(p))
}

#[test]
fn die_wurzel_im_npm_baum_ist_das_aeussere_paket() {
    assert_eq!(
        wurzel("/usr/lib/node_modules/@mariozechner/pi-coding-agent/dist/cli.js"),
        Some(PathBuf::from(
            "/usr/lib/node_modules/@mariozechner/pi-coding-agent"
        ))
    );
    assert_eq!(
        wurzel(
            "/home/u/.local/share/mise/installs/node/22/lib/node_modules/opencode-ai/node_modules/opencode-linux-x64/bin/opencode"
        ),
        Some(PathBuf::from(
            "/home/u/.local/share/mise/installs/node/22/lib/node_modules/opencode-ai"
        ))
    );
    assert_eq!(
        wurzel("/usr/lib/node_modules/@github/copilot/index.js"),
        Some(PathBuf::from("/usr/lib/node_modules/@github/copilot"))
    );
    assert_eq!(
        wurzel("/opt/n/lib/node_modules/x"),
        Some(PathBuf::from("/opt/n/lib/node_modules/x"))
    );
}

#[test]
fn ausserhalb_von_npm_das_programm_selbst() {
    assert_eq!(
        wurzel("/home/u/.opencode/bin/opencode"),
        Some(PathBuf::from("/home/u/.opencode/bin/opencode"))
    );
    // never the folder: /usr/bin holds the shells and node
    assert_eq!(
        wurzel("/usr/bin/opencode"),
        Some(PathBuf::from("/usr/bin/opencode"))
    );
    assert_eq!(wurzel("/"), None);
}

#[test]
fn unvollstaendige_npm_pfade_haben_keine_wurzel() {
    assert_eq!(wurzel("/usr/lib/node_modules"), None);
    assert_eq!(wurzel("/usr/lib/node_modules/@scope"), None);
    assert_eq!(
        wurzel("/usr/lib/node_modules/@scope/p"),
        Some(PathBuf::from("/usr/lib/node_modules/@scope/p"))
    );
}

#[test]
fn verboten_fuer_jedes_programm_einmal_und_sortiert() {
    let programme = [
        ("pi", Path::new("/usr/bin/pi")),
        ("copilot", Path::new("/usr/bin/copilot")),
        ("opencode", Path::new("/home/u/bin/opencode")),
        ("opencode", Path::new("/fehlt/opencode")),
        ("pi", Path::new("/usr/bin/pi-zwei")),
        ("claude", Path::new("/usr/bin/claude")),
    ];
    let echt = |p: &Path| -> Option<PathBuf> {
        match p.to_str()? {
            "/usr/bin/pi" | "/usr/bin/pi-zwei" => Some(PathBuf::from(
                "/usr/lib/node_modules/@mariozechner/pi-coding-agent/dist/cli.js",
            )),
            "/usr/bin/copilot" => Some(PathBuf::from(
                "/usr/lib/node_modules/@github/copilot/index.js",
            )),
            "/home/u/bin/opencode" => Some(PathBuf::from(
                "/home/u/n/lib/node_modules/opencode-ai/node_modules/opencode-linux-x64/bin/opencode",
            )),
            "/usr/bin/claude" => Some(PathBuf::from(
                "/usr/lib/node_modules/@anthropic-ai/claude-code/bin/claude.exe",
            )),
            _ => None,
        }
    };
    let kopf = |_: &Path| Some(b"\x7fELF".to_vec());
    let sichtbar = [Path::new("/usr"), Path::new("/home/u/n")];
    assert_eq!(
        zelle_verboten(programme, &sichtbar, echt, kopf, leer, gelesen),
        Ok(vec![
            PathBuf::from("/home/u/n/lib/node_modules/opencode-ai"),
            PathBuf::from("/usr/lib/node_modules/@anthropic-ai/claude-code"),
            PathBuf::from("/usr/lib/node_modules/@github/copilot"),
            PathBuf::from("/usr/lib/node_modules/@mariozechner/pi-coding-agent"),
        ])
    );
    assert_eq!(
        zelle_verboten([], &sichtbar, echt, kopf, leer, gelesen),
        Ok(Vec::<PathBuf>::new())
    );
    // a root the enclosure does not bind is left out; a folder of the same name prefix is not the folder
    assert_eq!(
        zelle_verboten(
            programme,
            &[Path::new("/usr/lib/node_modules/@github")],
            echt,
            kopf,
            leer,
            gelesen
        ),
        Ok(vec![PathBuf::from("/usr/lib/node_modules/@github/copilot")])
    );
    assert_eq!(
        zelle_verboten(
            programme,
            &[Path::new("/home/u/n/li")],
            echt,
            kopf,
            leer,
            gelesen
        ),
        Ok(Vec::<PathBuf>::new())
    );
    assert_eq!(
        zelle_verboten(programme, &[], echt, kopf, leer, gelesen),
        Ok(Vec::<PathBuf>::new())
    );
}

/// Z-W1 (decision of the orchestrator: fail closed): a hoisted platform package, a path of the store of pnpm and a shim
/// of pnpm end the start with the word of the form, not the path; counter probes: the nested npm form and a native
/// program outside npm.
#[test]
fn eine_ungemessene_paketform_endet_den_start() {
    let sichtbar = [Path::new("/usr"), Path::new("/home/u")];
    let elf = |_: &Path| Some(b"\x7fELF".to_vec());
    let geschoben = |_: &Path| {
        Some(PathBuf::from(
            "/usr/lib/node_modules/opencode-linux-x64/bin/opencode",
        ))
    };
    assert_eq!(
        zelle_verboten(
            [("opencode", Path::new("/usr/bin/opencode"))],
            &sichtbar,
            geschoben,
            elf,
            leer,
            gelesen
        ),
        Err("hochgezogen")
    );
    let pnpm = |_: &Path| {
        Some(PathBuf::from(
            "/home/u/.local/share/pnpm/global/5/node_modules/.pnpm/opencode-ai@1.0.0/node_modules/opencode-ai/bin/opencode",
        ))
    };
    assert_eq!(
        zelle_verboten(
            [("opencode", Path::new("/home/u/bin/opencode"))],
            &sichtbar,
            pnpm,
            elf,
            leer,
            gelesen
        ),
        Err("pnpm")
    );
    let selbst = |p: &Path| Some(p.to_path_buf());
    let shim = |_: &Path| {
        Some(b"#!/bin/sh\nbasedir=$(dirname \"$0\")\nexec node \"$basedir/global/5/node_modules/opencode-ai/bin/opencode\" \"$@\"\n".to_vec())
    };
    assert_eq!(
        zelle_verboten(
            [("opencode", Path::new("/home/u/.local/share/pnpm/opencode"))],
            &sichtbar,
            selbst,
            shim,
            leer,
            gelesen
        ),
        Err("shim")
    );
    // counter probes: the native program outside npm, and the nested form
    assert_eq!(
        zelle_verboten(
            [("opencode", Path::new("/home/u/.opencode/bin/opencode"))],
            &sichtbar,
            selbst,
            elf,
            leer,
            gelesen
        ),
        Ok(vec![PathBuf::from("/home/u/.opencode/bin/opencode")])
    );
    // a program that is not visible is not checked
    assert_eq!(
        zelle_verboten(
            [("opencode", Path::new("/usr/bin/opencode"))],
            &[Path::new("/opt")],
            geschoben,
            elf,
            leer,
            gelesen
        ),
        Ok(Vec::<PathBuf>::new())
    );
}

#[test]
fn gemessene_formen_je_harness() {
    let elf: &[u8] = b"\x7fELF";
    for (h, p) in [
        (
            "pi",
            "/usr/lib/node_modules/@mariozechner/pi-coding-agent/dist/cli.js",
        ),
        (
            "pi",
            "/n/lib/node_modules/@earendil-works/pi-coding-agent/dist/bundle/cli.js",
        ),
        (
            "copilot",
            "/n/lib/node_modules/@github/copilot/node_modules/@github/copilot-linux-x64/copilot",
        ),
        (
            "opencode",
            "/n/lib/node_modules/opencode-ai/node_modules/opencode-linux-x64/bin/opencode",
        ),
        ("opencode", "/home/u/.opencode/bin/opencode"),
    ] {
        assert_eq!(
            zelle_form_ungemessen(h, Path::new(p), Some(elf)),
            None,
            "{h} {p}"
        );
    }
    for (h, p, kopf, wort) in [
        // the package of another harness, an unknown harness in npm, a hoisted platform package
        (
            "pi",
            "/n/lib/node_modules/@github/copilot/index.js",
            Some(elf),
            "paket",
        ),
        (
            "copilot",
            "/n/lib/node_modules/@anthropic-ai/claude-code/bin/claude.exe",
            Some(elf),
            "paket",
        ),
        (
            "copilot",
            "/n/lib/node_modules/@github/copilot-linux-x64/copilot",
            Some(elf),
            "hochgezogen",
        ),
        (
            "opencode",
            "/n/lib/node_modules/opencode-darwin-arm64/bin/opencode",
            Some(elf),
            "hochgezogen",
        ),
        (
            "opencode",
            "/n/lib/node_modules/opencode-windows-x64/bin/opencode",
            Some(elf),
            "hochgezogen",
        ),
        (
            "opencode",
            "/n/lib/node_modules/opencode-win32-x64/bin/opencode",
            Some(elf),
            "hochgezogen",
        ),
        // the store of pnpm, a shim, an unreadable program, an incomplete npm path
        (
            "pi",
            "/n/node_modules/.pnpm/x@1/node_modules/@mariozechner/pi-coding-agent/dist/cli.js",
            Some(elf),
            "pnpm",
        ),
        (
            "pi",
            "/home/u/bin/pi",
            Some(b"#!/bin/sh\nexec node /x/.pnpm/y\n".as_slice()),
            "shim",
        ),
        (
            "pi",
            "/home/u/bin/pi",
            Some(b"#!/bin/sh\nexec node /x/node_modules/y\n".as_slice()),
            "shim",
        ),
        ("pi", "/home/u/bin/pi", None, "unlesbar"),
        ("pi", "/n/lib/node_modules", Some(elf), "npm-pfad"),
    ] {
        assert_eq!(
            zelle_form_ungemessen(h, Path::new(p), kopf),
            Some(wort),
            "{h} {p}"
        );
    }
    // a script without a package path stays (the stand-in harnesses of the test world are such programs), and so does a
    // native program that names node_modules (no script)
    for kopf in [&b"#!/bin/sh\necho gestartet\n"[..], b"\x7fELF node_modules"] {
        assert_eq!(
            zelle_form_ungemessen("pi", Path::new("/w/bin/pi"), Some(kopf)),
            None
        );
    }
}

/// claude: the npm package of a global install (`bin/claude.exe` is a hard link of the nested native program) and the native
/// program outside npm are measured; another package of its scope and a hoisted platform package are not.
#[test]
fn die_paketformen_von_claude() {
    let elf: &[u8] = b"\x7fELF";
    let scope = "/n/lib/node_modules/@anthropic-ai";
    for (p, wort) in [
        (format!("{scope}/claude-code/bin/claude.exe"), None),
        (
            format!("{scope}/claude-code/node_modules/@anthropic-ai/claude-code-linux-x64/claude"),
            None,
        ),
        (
            "/home/u/.local/share/claude/versions/2.1.346".to_owned(),
            None,
        ),
        (format!("{scope}/anders/bin/claude.exe"), Some("paket")),
        (
            format!("{scope}/claude-code-linux-x64/claude"),
            Some("hochgezogen"),
        ),
    ] {
        assert_eq!(
            zelle_form_ungemessen("claude", Path::new(&p), Some(elf)),
            wort,
            "{p}"
        );
    }
}

/// claude: a platform package beside the root ends the start; counter probes: another name with a platform word, and
/// nothing beside it.
#[test]
fn ein_plattformpaket_neben_claude_endet_den_start() {
    let scope = "/home/u/.bun/install/global/node_modules/@anthropic-ai";
    let programm = format!("{scope}/claude-code/bin/claude.exe");
    let wurzel = Ok(vec![PathBuf::from(format!("{scope}/claude-code"))]);
    for (daneben, erwartet) in [
        (Some("claude-code-linux-x64"), Err("hochgezogen")),
        (Some("claude-code-darwin-arm64"), Err("hochgezogen")),
        (Some("sdk-linux-x64"), wurzel.clone()),
        (None, wurzel),
    ] {
        let namen = |d: &Path| {
            assert_eq!(d, Path::new(scope));
            Some(
                ["claude-code"]
                    .into_iter()
                    .chain(daneben)
                    .map(OsString::from)
                    .collect(),
            )
        };
        assert_eq!(
            zelle_verboten(
                [("claude", Path::new(&programm))],
                &[Path::new("/home/u")],
                |p: &Path| Some(p.to_path_buf()),
                |_: &Path| Some(b"\x7fELF".to_vec()),
                namen,
                gelesen,
            ),
            erwartet,
            "{daneben:?}"
        );
    }
}

/// The head of a program is its first 4096 bytes exactly: a short file comes whole, a long one cut, a missing one is
/// `None`.
#[test]
fn der_kopf_sind_die_ersten_4096_bytes_einer_lesbaren_datei() {
    let o = std::env::temp_dir().join(format!("lauf-kopf-lesen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).expect("folder");
    let kurz = o.join("kurz");
    std::fs::write(&kurz, b"#!/usr/bin/env node\n").expect("short");
    assert_eq!(kopf_lesen(&kurz), Some(b"#!/usr/bin/env node\n".to_vec()));
    let lang = o.join("lang");
    let inhalt: Vec<u8> = (0..5000u32)
        .map(|i| u8::try_from(i % 251).expect("byte"))
        .collect();
    std::fs::write(&lang, &inhalt).expect("long");
    assert_eq!(kopf_lesen(&lang), Some(inhalt[..4096].to_vec()));
    assert_eq!(kopf_lesen(&o.join("fehlt")), None);
    std::fs::remove_dir_all(&o).expect("clean");
}

/// M1: a tool that hoists (bun, yarn, npm in a project) puts the platform package beside the package; the starter of
/// the package is measured, but the native program beside it lies outside the forbidden root, so the start ends with
/// `hochgezogen` (fail closed). Counter probes: the nested form, a sibling of another name or without a platform word,
/// a program outside npm, pi.
#[test]
fn ein_plattformpaket_neben_der_wurzel_endet_den_start() {
    fn start(
        harness: &str,
        programm: &str,
        namen: impl FnMut(&Path) -> Option<Vec<OsString>>,
    ) -> Result<Vec<PathBuf>, &'static str> {
        zelle_verboten(
            [(harness, Path::new(programm))],
            &[Path::new("/home/u")],
            |p: &Path| Some(p.to_path_buf()),
            |_: &Path| Some(b"\x7fELF".to_vec()),
            namen,
            gelesen,
        )
    }
    let nm = "/home/u/.bun/install/global/node_modules";
    let namen_in = |ordner: &str, liste: &[&str]| {
        let ordner = PathBuf::from(ordner);
        let liste: Vec<OsString> = liste.iter().map(OsString::from).collect();
        move |d: &Path| {
            Some(if d == ordner {
                liste.clone()
            } else {
                Vec::new()
            })
        }
    };
    let opencode = format!("{nm}/opencode-ai/bin/opencode");
    let copilot = format!("{nm}/@github/copilot/npm-loader.js");
    for plattform in [
        "opencode-linux-x64",
        "opencode-linux-arm64-musl",
        "opencode-darwin-arm64",
    ] {
        assert_eq!(
            start(
                "opencode",
                &opencode,
                namen_in(nm, &["opencode-ai", plattform])
            ),
            Err("hochgezogen"),
            "{plattform}"
        );
    }
    let scope = "/home/u/.bun/install/global/node_modules/@github";
    assert_eq!(
        start(
            "copilot",
            &copilot,
            namen_in(scope, &["copilot", "copilot-linux-x64"])
        ),
        Err("hochgezogen")
    );
    // a folder that cannot be read: fail closed
    assert_eq!(
        start("opencode", &opencode, |_: &Path| None),
        Err("unlesbar")
    );
    // counter probes
    for andere in [
        &["opencode-ai", "anders-linux-x64", "opencode-plugin"][..],
        &["opencode-ai"][..],
    ] {
        assert_eq!(
            start("opencode", &opencode, namen_in(nm, andere)),
            Ok(vec![PathBuf::from(format!("{nm}/opencode-ai"))]),
            "{andere:?}"
        );
    }
    assert_eq!(
        start("copilot", &copilot, namen_in(nm, &["copilot-linux-x64"])),
        Ok(vec![PathBuf::from(format!("{nm}/@github/copilot"))])
    );
    let verschachtelt = format!("{nm}/opencode-ai/node_modules/opencode-linux-x64/bin/opencode");
    assert_eq!(
        start("opencode", &verschachtelt, namen_in(nm, &["opencode-ai"])),
        Ok(vec![PathBuf::from(format!("{nm}/opencode-ai"))])
    );
    // outside npm no folder is read; pi has no platform package
    assert_eq!(
        start("opencode", "/home/u/.opencode/bin/opencode", |_: &Path| {
            None
        }),
        Ok(vec![PathBuf::from("/home/u/.opencode/bin/opencode")])
    );
    let pi = format!("{nm}/@mariozechner/pi-coding-agent/dist/cli.js");
    assert_eq!(
        start("pi", &pi, |_: &Path| None),
        Ok(vec![PathBuf::from(format!(
            "{nm}/@mariozechner/pi-coding-agent"
        ))])
    );
}

/// N3: a visible program whose path ends at `node_modules` or at a scope has no root; it ends the start (fail closed)
/// instead of starting without the cell. Counter probe: the same path outside every visible folder is left out.
#[test]
fn ein_npm_pfad_ohne_wurzel_endet_den_start() {
    let elf = |_: &Path| Some(b"\x7fELF".to_vec());
    for ende in ["/usr/lib/node_modules", "/usr/lib/node_modules/@github"] {
        let hin = move |_: &Path| Some(PathBuf::from(ende));
        assert_eq!(
            zelle_verboten(
                [("copilot", Path::new("/usr/bin/copilot"))],
                &[Path::new("/usr")],
                hin,
                elf,
                leer,
                gelesen
            ),
            Err("npm-pfad"),
            "{ende}"
        );
        assert_eq!(
            zelle_verboten(
                [("copilot", Path::new("/usr/bin/copilot"))],
                &[Path::new("/opt")],
                hin,
                elf,
                leer,
                gelesen
            ),
            Ok(Vec::new()),
            "{ende}"
        );
    }
}

/// M2: a package of pi starts only in a version whose sources of `!` commands are read; any other version, or none,
/// ends the start with `fassung`. Counter probes: each read version, and copilot without a binding.
#[test]
fn nur_gelesene_fassungen_von_pi_starten() {
    let nm = "/n/lib/node_modules";
    let start = |programm: &str, f: &'static str| {
        zelle_verboten(
            [("pi", Path::new(programm))],
            &[Path::new("/n")],
            |p: &Path| Some(p.to_path_buf()),
            |_: &Path| Some(b"\x7fELF".to_vec()),
            leer,
            move |w: &Path| {
                let (name, _) = gelesen(w)?;
                (!f.is_empty()).then(|| (name, f.to_owned()))
            },
        )
    };
    let earendil = format!("{nm}/@earendil-works/pi-coding-agent/dist/cli.js");
    let mario = format!("{nm}/@mariozechner/pi-coding-agent/dist/cli.js");
    for (programm, f) in [
        (&earendil, "1.6.1"),
        (&earendil, "1.7.0"),
        (&mario, "0.73.1"),
    ] {
        assert!(start(programm, f).is_ok(), "{programm} {f}");
    }
    for (programm, f) in [
        (&earendil, "1.8.0"),
        (&earendil, "0.73.1"),
        (&earendil, ""),
        (&mario, "1.7.0"),
        (&mario, ""),
    ] {
        assert_eq!(start(programm, f), Err("fassung"), "{programm} {f}");
    }
    // M3: the name in package.json must be the package of the root, and a pi outside an npm tree has no read version
    let fremd = |programm: &str, name: &'static str| {
        zelle_verboten(
            [("pi", Path::new(programm))],
            &[Path::new("/n")],
            |p: &Path| Some(p.to_path_buf()),
            |_: &Path| Some(b"\x7fELF".to_vec()),
            leer,
            move |_: &Path| Some((name.to_owned(), "1.7.0".to_owned())),
        )
    };
    assert!(fremd(&earendil, "@earendil-works/pi-coding-agent").is_ok());
    for name in ["@mariozechner/pi-coding-agent", "pi-coding-agent", "anders"] {
        assert_eq!(fremd(&earendil, name), Err("fassung"), "{name}");
    }
    for ausserhalb in [
        "/n/bin/pi",
        "/n/pi-mono/packages/coding-agent/dist/cli.js",
        "/m/bin/pi",
    ] {
        assert_eq!(
            fremd(ausserhalb, "@earendil-works/pi-coding-agent"),
            Err("fassung"),
            "{ausserhalb}"
        );
    }
    // a root the enclosure does not bind (outside `/n`) is still asked; read, it is left out
    let unsichtbar = "/m/lib/node_modules/@earendil-works/pi-coding-agent/dist/cli.js";
    assert_eq!(fremd(unsichtbar, "anders"), Err("fassung"));
    assert_eq!(
        fremd(unsichtbar, "@earendil-works/pi-coding-agent"),
        Ok(Vec::new())
    );
    // counter probe: opencode outside an npm tree has no binding
    let opencode = zelle_verboten(
        [("opencode", Path::new("/n/bin/opencode"))],
        &[Path::new("/n")],
        |p: &Path| Some(p.to_path_buf()),
        |_: &Path| Some(b"\x7fELF".to_vec()),
        leer,
        |_: &Path| None,
    );
    assert_eq!(opencode, Ok(vec![PathBuf::from("/n/bin/opencode")]));
    let copilot = zelle_verboten(
        [(
            "copilot",
            Path::new("/n/lib/node_modules/@github/copilot/index.js"),
        )],
        &[Path::new("/n")],
        |p: &Path| Some(p.to_path_buf()),
        |_: &Path| Some(b"\x7fELF".to_vec()),
        leer,
        |_: &Path| None,
    );
    assert_eq!(
        copilot,
        Ok(vec![PathBuf::from("/n/lib/node_modules/@github/copilot")])
    );
}

#[test]
fn die_fassung_steht_in_package_json() {
    let ordner = std::env::temp_dir().join(format!("wb-fassung-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).expect("folder");
    assert_eq!(fassung_lesen(&ordner), None);
    for (text, erwartet) in [
        (
            "{\"name\":\"x\",\"dependencies\":{\"version\":\"0\"},\"version\":\"1.7.0\"}",
            Some(("x", "1.7.0")),
        ),
        ("{\"version\":\"1.7.0\"}", None),
        ("{\"name\":\"x\"}", None),
        ("{\"name\":1,\"version\":\"1.7.0\"}", None),
        ("{\"name\":\"x\",\"version\":1}", None),
        ("[\"version\"]", None),
        ("kein json", None),
    ] {
        std::fs::write(ordner.join("package.json"), text).expect("file");
        let paar = fassung_lesen(&ordner);
        assert_eq!(
            paar.as_ref().map(|(n, f)| (n.as_str(), f.as_str())),
            erwartet,
            "{text}"
        );
    }
    std::fs::remove_dir_all(&ordner).expect("clean up");
}

/// M2: pi starts only with `--no-extensions` and `--no-approve` and without an option that trusts the working folder;
/// another harness is not asked.
#[test]
fn pi_startet_nur_unvertraut_und_ohne_fremde_erweiterungen() {
    let a = |w: &[&str]| w.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let gut = a(&[
        "/usr/bin/pi",
        "--no-extensions",
        "-e",
        "/g.js",
        "-e",
        "builtin:mcp",
        "--no-approve",
    ]);
    assert_eq!(pi_argv_ungeprueft("pi", &gut), None);
    // without `-e`, and with one pair, the order holds as well; words after the options are free
    for auch in [
        a(&["/usr/bin/pi", "--no-extensions", "--no-approve"]),
        a(&[
            "/usr/bin/pi",
            "--no-extensions",
            "-e",
            "/g.js",
            "--no-approve",
            "--model",
            "m",
            "--",
            "x",
        ]),
    ] {
        assert_eq!(pi_argv_ungeprueft("pi", &auch), None, "{auch:?}");
    }
    for schlecht in [
        a(&["/usr/bin/pi", "-e", "/g.js", "--no-approve"]),
        a(&["/usr/bin/pi", "--no-extensions", "-e", "/g.js"]),
        a(&[
            "/usr/bin/pi",
            "--no-extensions",
            "--no-approve",
            "--approve",
        ]),
        a(&["/usr/bin/pi", "--no-extensions", "--no-approve", "-a"]),
        a(&["/usr/bin/pi"]),
        // N7: the place counts: a value of `-e`, a message after `--`, the wrong order, a word between
        a(&["/usr/bin/pi", "--no-extensions", "-e", "--no-approve"]),
        a(&[
            "/usr/bin/pi",
            "--no-extensions",
            "-e",
            "/g.js",
            "--",
            "--no-approve",
        ]),
        a(&[
            "/usr/bin/pi",
            "--no-approve",
            "-e",
            "/g.js",
            "--no-extensions",
        ]),
        a(&[
            "/usr/bin/pi",
            "--no-extensions",
            "--model",
            "m",
            "--no-approve",
        ]),
        a(&["/usr/bin/pi", "--model", "--no-extensions", "--no-approve"]),
    ] {
        assert_eq!(
            pi_argv_ungeprueft("pi", &schlecht),
            Some("pi-argumente"),
            "{schlecht:?}"
        );
    }
    assert_eq!(
        pi_argv_ungeprueft("copilot", &a(&["/usr/bin/copilot"])),
        None
    );
    assert_eq!(
        pi_argv_ungeprueft("opencode", &a(&["/usr/bin/opencode", "--approve"])),
        None
    );
}

/// The real host for the forbidden places (review of the orchestrator, 15.12.2026): a program that cannot be resolved
/// for another reason than a missing path (its folder cannot be searched) ends the start with `unlesbar`; alt: it had
/// no root and nothing forbade it. Counter probes: a missing program has no root, the same folder searchable gives its
/// program. Needs an account without `CAP_DAC_READ_SEARCH`.
#[cfg(unix)]
#[test]
fn ein_programm_das_sich_nicht_aufloesen_laesst_endet_den_start() {
    use std::os::unix::fs::PermissionsExt;
    let o = std::env::temp_dir().join(format!("lauf-zelle-zu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    let zu = o.join("zu");
    std::fs::create_dir_all(&zu).expect("folder");
    std::fs::write(o.join("tool"), b"\x7fELF").expect("program");
    std::fs::write(zu.join("opencode"), b"\x7fELF").expect("program");
    let echt = std::fs::canonicalize(&o).expect("real");
    let sichtbar = [echt.as_path()];
    let tool = o.join("tool");
    let fehlt = o.join("fehlt/opencode");
    let gesperrt = zu.join("opencode");
    let modus =
        |m: u32| std::fs::set_permissions(&zu, std::fs::Permissions::from_mode(m)).expect("mode");
    modus(0o600);
    let ohne = super::zelle_verboten_echt(
        [
            ("opencode", tool.as_path()),
            ("opencode", gesperrt.as_path()),
        ],
        &sichtbar,
    );
    modus(0o700);
    assert_eq!(ohne, Err("unlesbar"));
    assert_eq!(
        super::zelle_verboten_echt(
            [("opencode", tool.as_path()), ("opencode", fehlt.as_path())],
            &sichtbar
        ),
        Ok(vec![echt.join("tool")])
    );
    assert_eq!(
        super::zelle_verboten_echt(
            [
                ("opencode", tool.as_path()),
                ("opencode", gesperrt.as_path())
            ],
            &sichtbar
        ),
        Ok(vec![echt.join("tool"), echt.join("zu/opencode")])
    );
    std::fs::remove_dir_all(&o).expect("clean");
}

/// The names of a folder are all its names, or `None` when it cannot be read (`0300`: writable and searchable, not
/// readable) or is missing. Needs an account without `CAP_DAC_READ_SEARCH`.
#[cfg(unix)]
#[test]
fn die_namen_eines_ordners_oder_keine() {
    use std::os::unix::fs::PermissionsExt;
    let o = std::env::temp_dir().join(format!("lauf-zelle-namen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(o.join("b")).expect("folder");
    std::fs::write(o.join("a"), b"x").expect("file");
    let mut namen = super::ordner_namen(&o).expect("names");
    namen.sort();
    assert_eq!(namen, vec![OsString::from("a"), OsString::from("b")]);
    assert_eq!(super::ordner_namen(&o.join("fehlt")), None);
    std::fs::set_permissions(&o, std::fs::Permissions::from_mode(0o300)).expect("mode");
    let zu = super::ordner_namen(&o);
    std::fs::set_permissions(&o, std::fs::Permissions::from_mode(0o700)).expect("mode");
    assert_eq!(zu, None);
    std::fs::remove_dir_all(&o).expect("clean");
}

/// A harness in, on or above a place bound for git ends the start, also behind a link, in an npm tree and at a path without
/// a root. Counter probes: the same programs beside the place (a name with the same beginning too) and a missing program
/// beside it; a missing program in the place ends the start, the agent could put one there.
#[cfg(unix)]
#[test]
fn ein_harness_in_einem_ort_von_git_endet_den_start() {
    use std::os::unix::fs::symlink;
    let o = std::env::temp_dir().join(format!("lauf-zelle-git-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    let legen = |rel: &str| {
        let p = o.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("folder");
        std::fs::write(&p, b"\x7fELF").expect("program");
        p
    };
    let im_ort = legen("repo.git/werkzeug/opencode");
    let im_npm = legen("repo.git/node_modules/opencode-ai/bin/opencode");
    let ohne_wurzel = legen("repo.git/leer/node_modules");
    let daneben = legen("repo.git-daneben/opencode");
    let darueber = legen("lib/node_modules/opencode-ai/bin/opencode");
    let im_paket = o.join("lib/node_modules/opencode-ai/repo");
    std::fs::create_dir_all(&im_paket).expect("folder");
    let verweis = o.join("verweis");
    symlink(&im_ort, &verweis).expect("link");
    let ort_verweis = o.join("ort");
    symlink(o.join("repo.git"), &ort_verweis).expect("link");
    let fehlt_im_ort = o.join("repo.git/fehlt");
    let fehlt = o.join("fehlt/opencode");
    let git = o.join("repo.git");
    let pruefen = |programme: &[&PathBuf], ort: &PathBuf| {
        super::harness_ausser_git(
            programme.iter().map(|p| p.as_path()),
            std::slice::from_ref(ort),
        )
    };
    for p in [&im_ort, &im_npm, &ohne_wurzel, &verweis, &fehlt_im_ort] {
        // the second program counts as well as the first
        assert_eq!(pruefen(&[&daneben, p], &git), Err("git-ort"), "{p:?}");
        assert_eq!(pruefen(&[p], &ort_verweis), Err("git-ort"), "{p:?}");
    }
    assert_eq!(pruefen(&[&darueber], &im_paket), Err("git-ort"));
    assert_eq!(pruefen(&[&daneben, &darueber, &fehlt], &git), Ok(()));
    assert_eq!(pruefen(&[&daneben], &o.join("fehlt")), Ok(()));
    std::fs::remove_dir_all(&o).expect("clean");
}

/// A program or a place that cannot be resolved ends the check. Counter probe: the same folder searchable. Needs an account
/// without `CAP_DAC_READ_SEARCH`.
#[cfg(unix)]
#[test]
fn ein_unlesbarer_ort_von_git_endet_den_start() {
    use std::os::unix::fs::PermissionsExt;
    let o = std::env::temp_dir().join(format!("lauf-zelle-git-zu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    let zu = o.join("zu");
    std::fs::create_dir_all(zu.join("ort")).expect("folder");
    std::fs::create_dir_all(o.join("ort")).expect("folder");
    std::fs::write(zu.join("opencode"), b"\x7fELF").expect("program");
    std::fs::write(o.join("tool"), b"\x7fELF").expect("program");
    let modus =
        |m: u32| std::fs::set_permissions(&zu, std::fs::Permissions::from_mode(m)).expect("mode");
    let beide = || {
        (
            super::harness_ausser_git([zu.join("opencode").as_path()], &[o.join("ort")]),
            super::harness_ausser_git([o.join("tool").as_path()], &[zu.join("ort")]),
        )
    };
    modus(0o600);
    let gesperrt = beide();
    modus(0o700);
    assert_eq!(gesperrt, (Err("unlesbar"), Err("unlesbar")));
    assert_eq!(beide(), (Ok(()), Ok(())));
    std::fs::remove_dir_all(&o).expect("clean");
}

/// The way to a harness never leads through a place bound for git, although the program lies outside: a link there, the middle
/// of a chain of two links, a linked folder, a link without a target. Counter probes: the same links beside the place.
#[cfg(unix)]
#[test]
fn ein_verweis_in_einem_ort_von_git_endet_den_start() {
    use std::os::unix::fs::symlink;
    let o = std::env::temp_dir().join(format!("lauf-zelle-git-weg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    let git = o.join("repo");
    for ordner in ["repo", "daneben", "werkzeug", "bin"] {
        std::fs::create_dir_all(o.join(ordner)).expect("folder");
    }
    std::fs::write(o.join("werkzeug/opencode"), b"\x7fELF").expect("program");
    let pruefen = |p: PathBuf| super::harness_ausser_git([p.as_path()], std::slice::from_ref(&git));
    for (ort, erwartet) in [("repo", Err("git-ort")), ("daneben", Ok(()))] {
        let hier = o.join(ort);
        // one link, with a target relative to its folder
        symlink("../werkzeug/opencode", hier.join("opencode")).expect("link");
        assert_eq!(pruefen(hier.join("opencode")), erwartet, "{ort}: link");
        // two links, the middle one here
        let erster = o.join("bin").join(ort);
        symlink(hier.join("opencode"), &erster).expect("link");
        assert_eq!(pruefen(erster), erwartet, "{ort}: chain");
        // a folder that is a link to a link here
        symlink(o.join("werkzeug"), hier.join("ordner")).expect("link");
        let ordner = o.join("bin").join(format!("ordner-{ort}"));
        symlink(hier.join("ordner"), &ordner).expect("link");
        assert_eq!(
            pruefen(ordner.join("opencode")),
            erwartet,
            "{ort}: linked folder"
        );
        // a link whose target is missing
        symlink(o.join("fehlt"), hier.join("leer")).expect("link");
        assert_eq!(pruefen(hier.join("leer")), erwartet, "{ort}: no target");
    }
    // a chain that never ends
    symlink(o.join("bin/kreis"), o.join("bin/kreis")).expect("link");
    assert_eq!(pruefen(o.join("bin/kreis")), Err("unlesbar"));
    std::fs::remove_dir_all(&o).expect("clean");
}

/// The way names each part, the link and the parts of its target; the resolved program is the one of `canonicalize`.
#[cfg(unix)]
#[test]
fn der_weg_zu_einem_programm_nennt_jeden_schritt() {
    use std::os::unix::fs::symlink;
    let o = std::env::temp_dir().join(format!("lauf-zelle-weg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(o.join("a")).expect("folder");
    std::fs::create_dir_all(o.join("b")).expect("folder");
    let o = std::fs::canonicalize(&o).expect("real");
    std::fs::write(o.join("b/tool"), b"\x7fELF").expect("program");
    symlink("../b/./tool", o.join("a/tool")).expect("link");
    let (weg, echt) = super::weg_zum_programm(&o.join("a/tool")).expect("way");
    let davor = o.ancestors().count() - 1;
    assert_eq!(
        weg[davor - 1..],
        [
            o.clone(),
            o.join("a"),
            o.join("a/tool"),
            o.join("b"),
            o.join("b/tool")
        ]
    );
    assert_eq!(echt, Some(o.join("b/tool")));
    let (weg, echt) = super::weg_zum_programm(&o.join("a/fehlt/tool")).expect("way");
    assert_eq!(weg.last(), Some(&o.join("a/fehlt")));
    assert_eq!(echt, None);
    std::fs::remove_dir_all(&o).expect("clean");
}

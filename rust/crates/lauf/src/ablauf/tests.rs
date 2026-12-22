//! Tests of the small pure parts of the steps: the bundle of the enclosure, the `TERM` of the harness, the target of the
//! local route.

use super::*;

#[test]
fn the_certificate_of_the_ca_stands_on_a_line_of_its_own() {
    let ca = b"-----BEGIN CERTIFICATE-----\nX\n-----END CERTIFICATE-----\n";
    let mit = bundle_inhalt(b"A\n".to_vec(), ca);
    assert_eq!(mit, [b"A\n".as_slice(), ca].concat());
    let ohne = bundle_inhalt(b"A".to_vec(), ca);
    assert_eq!(ohne, [b"A\n".as_slice(), ca].concat());
    assert_eq!(bundle_inhalt(Vec::new(), ca), ca.to_vec());
}

#[test]
fn term_is_the_own_word_or_dumb() {
    assert_eq!(
        term_wert(Some("xterm-256color".to_owned())),
        "xterm-256color"
    );
    for schlecht in ["", "a b", "x\u{1b}", "ä"] {
        assert_eq!(term_wert(Some(schlecht.to_owned())), "dumb", "{schlecht:?}");
    }
    assert_eq!(term_wert(None), "dumb");
}

#[test]
fn the_target_of_the_local_route_names_scheme_host_port_and_path() {
    let einst = einstellungen::lesen(
        br#"{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:11434/v1","modell":"qwen3:8b","netzziele":[]}],"kunden":[],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#,
    )
    .expect("settings");
    let ziel = einst
        .route("lokal-beispiel")
        .and_then(Route::ziel)
        .expect("target");
    assert_eq!(ziel_text(ziel), "http://127.0.0.1:11434/v1");
}

#[test]
fn the_folder_of_a_bare_start_file_name_is_the_current_folder() {
    let hier = std::fs::canonicalize(".").expect("cwd");
    assert_eq!(startordner(Path::new("start.json")), Some(hier.clone()));
    assert_eq!(startordner(Path::new("./start.json")), Some(hier));
    assert_eq!(
        startordner(Path::new("/nicht/da/start.json")),
        None,
        "a folder that does not exist"
    );
}

#[test]
fn the_folders_of_the_key_files_and_of_the_settings_are_protected_once() {
    let text = r#"{"fassung":1,"einstellungen":"/srv/beispiel/einst/e.json","vault":"/srv/beispiel/vault","protokoll":"/srv/beispiel/log","zustand":"/srv/beispiel/zustand","laufzeit":"/run/wb","sitzungen":"/srv/beispiel/s","gespraeche":"/srv/beispiel/zustand/gespraeche","heim":"/srv/beispiel/heim","path":"/usr/bin:/bin","programme":{"rangkern":"/usr/lib/werkbank/rangkern","modellweg":"/usr/lib/werkbank/werkbank-modellweg","kind":"/usr/lib/werkbank/werkbank-lauf-kind","such_mcp":"/usr/lib/werkbank/such-mcp","weiter":"/usr/lib/werkbank/einschluss-weiter"},"harness":{"pi":"/srv/beispiel/bin/pi"},"programmordner":["/srv/beispiel/bin"],"schluessel":{"lokal":"/srv/beispiel/k/lokal","cloud":"/srv/beispiel/k/cloud","im-zustand":"/srv/beispiel/zustand/x","an-der-wurzel":"/wurzel"},"ca_zulassung":"offen"}"#;
    let k = crate::konfig::lesen_text(text.as_bytes()).expect("configuration");
    let p = |t: &str| PathBuf::from(t);
    let liste = geschuetzte_ordner(
        &k,
        Path::new("/srv/beispiel/start"),
        Some(Path::new("/srv/beispiel/zaehl")),
    );
    assert_eq!(
        liste,
        [
            p("/srv/beispiel/vault"),
            p("/srv/beispiel/log"),
            p("/srv/beispiel/start"),
            p("/srv/beispiel/zustand"),
            p("/srv/beispiel/zustand/gespraeche"),
            p("/run/wb"),
            p("/srv/beispiel/zaehl"),
            p("/srv/beispiel/einst"),
            p("/srv/beispiel/k"),
        ],
        "the folder of the settings and of the keys, once each; neither the state folder again nor the root"
    );
    let ohne = geschuetzte_ordner(&k, Path::new("/srv/beispiel/start"), None);
    assert_eq!(ohne.len(), 8);
}

// Linux only: the count of threads is read from `/proc/self/status` (kind.rs `faeden`); macOS has no `/proc`, so the
// count is unreadable there and the contract treats the program as single threaded (see the test below).
#[cfg(target_os = "linux")]
#[test]
fn a_second_thread_makes_the_children_refuse_to_start() {
    // the test runner has more than one thread; the helper thread makes it certain whatever `--test-threads` says
    let (halt, wartet) = std::sync::mpsc::channel::<()>();
    let faden = std::thread::spawn(move || {
        let _ = wartet.recv();
    });
    let ergebnis = einthreadig_oder_intern();
    drop(halt);
    faden.join().expect("helper thread");
    assert_eq!(ergebnis, Err(Fehler::Intern));
}

#[cfg(not(target_os = "linux"))]
#[test]
fn without_a_readable_count_of_threads_the_fork_condition_holds_even_with_a_second_thread() {
    let (halt, wartet) = std::sync::mpsc::channel::<()>();
    let faden = std::thread::spawn(move || {
        let _ = wartet.recv();
    });
    let ergebnis = einthreadig_oder_intern();
    drop(halt);
    faden.join().expect("helper thread");
    assert_eq!(kind::faeden(), None, "no /proc here");
    assert_eq!(ergebnis, Ok(()));
}

#[test]
fn a_file_is_recorded_once_it_exists_and_a_refused_name_never() {
    let o = std::env::temp_dir().join(format!("lauf-spuren-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).expect("folder");
    let mut spuren = Spuren::default();
    // a fault before the file exists (the folder is missing): nothing recorded
    assert!(spuren.schreiben(&o.join("fehlt/a"), b"x").is_err());
    assert_eq!(spuren.0, Vec::<PathBuf>::new());
    // a taken name: refused, not recorded, not removed
    std::fs::write(o.join("fremd"), b"F").expect("write");
    assert!(spuren.schreiben(&o.join("fremd"), b"x").is_err());
    assert_eq!(spuren.0, Vec::<PathBuf>::new());
    // a new file: recorded, written, removed
    spuren.schreiben(&o.join("eigen"), b"E").expect("write");
    assert_eq!(spuren.0, [o.join("eigen")]);
    assert_eq!(std::fs::read(o.join("eigen")).expect("read"), b"E");
    spuren.loeschen();
    assert_eq!(spuren.0, Vec::<PathBuf>::new());
    assert!(!o.join("eigen").exists());
    assert_eq!(std::fs::read(o.join("fremd")).expect("read"), b"F");
    let _ = std::fs::remove_dir_all(&o);
}

#[test]
fn a_start_folder_is_free_only_without_a_pid_file_or_a_link_of_that_name() {
    let o = std::env::temp_dir().join(format!("lauf-frei-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).expect("folder");
    assert_eq!(startordner_frei(&o), Ok(()));
    for name in SESSIONSDATEIEN {
        std::fs::write(o.join(name), b"1\n").expect("write");
        assert_eq!(
            startordner_frei(&o),
            Err(Fehler::StartordnerBelegt),
            "{name}"
        );
        std::fs::remove_file(o.join(name)).expect("remove");
        // a link to nothing counts too
        std::os::unix::fs::symlink("/nonexistent", o.join(name)).expect("link");
        assert_eq!(
            startordner_frei(&o),
            Err(Fehler::StartordnerBelegt),
            "{name} link"
        );
        std::fs::remove_file(o.join(name)).expect("remove");
    }
    // a fault other than "not there" is no proof of "free" (fail closed): a folder that may not be searched
    if !rustix::process::geteuid().is_root() {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&o, std::fs::Permissions::from_mode(0o000)).expect("mode");
        assert_eq!(startordner_frei(&o), Err(Fehler::StartordnerBelegt));
        std::fs::set_permissions(&o, std::fs::Permissions::from_mode(0o700)).expect("mode");
    }
    let _ = std::fs::remove_dir_all(&o);
}

#[test]
#[allow(clippy::too_many_lines)]
fn step_1_takes_the_start_file_alone_or_after_the_option_of_the_report() {
    let os = |w: &[&str]| -> Vec<OsString> { w.iter().map(OsString::from).collect() };
    let eins = os(&["/srv/beispiel/start.json"]);
    assert_eq!(aufruf_lesen(&eins), Ok((None, false, &eins[0])));
    let drei = os(&[
        "--meldung",
        "/srv/beispiel/m.sock",
        "/srv/beispiel/start.json",
    ]);
    assert_eq!(
        aufruf_lesen(&drei),
        Ok((Some(Path::new("/srv/beispiel/m.sock")), false, &drei[2]))
    );
    // a worker: --worker right after the path of the report (decision of the orchestrator, 28.11.2026)
    let vier = os(&[
        "--meldung",
        "/srv/beispiel/m.sock",
        "--worker",
        "/srv/beispiel/start.json",
    ]);
    assert_eq!(
        aufruf_lesen(&vier),
        Ok((Some(Path::new("/srv/beispiel/m.sock")), true, &vier[3]))
    );
    for schlecht in [
        &["--worker"][..],
        &["--worker", "/srv/beispiel/start.json"][..],
        &["/srv/beispiel/start.json", "--worker"][..],
        &["--meldung", "/srv/beispiel/m.sock", "--worker"][..],
        &["--meldung", "--worker", "/srv/beispiel/start.json"][..],
        &[
            "--worker",
            "--meldung",
            "/srv/beispiel/m.sock",
            "/srv/beispiel/start.json",
        ][..],
        &[
            "--meldung",
            "/srv/beispiel/m.sock",
            "/srv/beispiel/start.json",
            "--worker",
        ][..],
        &["--meldung", "/srv/beispiel/m.sock", "--worker", "--worker"][..],
        &["--meldung", "/srv/beispiel/m.sock", "--worker", "--meldung"][..],
        &[
            "--meldung",
            "/srv/beispiel/m.sock",
            "--worker",
            "--worker",
            "/srv/beispiel/start.json",
        ][..],
        &[
            "--meldung",
            "m.sock",
            "--worker",
            "/srv/beispiel/start.json",
        ][..],
        &[
            "--meldung",
            "/srv/beispiel/m.sock",
            "--Worker",
            "/srv/beispiel/start.json",
        ][..],
        &[
            "--meldung",
            "/srv/beispiel/m.sock",
            "--worker=1",
            "/srv/beispiel/start.json",
        ][..],
        &[
            "--melden",
            "/srv/beispiel/m.sock",
            "--worker",
            "/srv/beispiel/start.json",
        ][..],
        &["--meldung"][..],
    ] {
        assert_eq!(
            aufruf_lesen(&os(schlecht)),
            Err(Fehler::Aufruf),
            "{schlecht:?}"
        );
    }
    for schlecht in [
        &[][..],
        &["--meldung"][..],
        &["--meldung", "m.sock", "/srv/beispiel/start.json"][..],
        &["--meldung", "./m.sock", "/srv/beispiel/start.json"][..],
        &["--meldung", "", "/srv/beispiel/start.json"][..],
        &["a", "b"][..],
        &["--meldung", "/srv/beispiel/m.sock"][..],
        &[
            "/srv/beispiel/start.json",
            "--meldung",
            "/srv/beispiel/m.sock",
        ][..],
        &["--meldung=/srv/beispiel/m.sock", "/srv/beispiel/start.json"][..],
        &[
            "--melden",
            "/srv/beispiel/m.sock",
            "/srv/beispiel/start.json",
        ][..],
        &["--meldung", "/a", "/b", "/c"][..],
    ] {
        assert_eq!(
            aufruf_lesen(&os(schlecht)),
            Err(Fehler::Aufruf),
            "{schlecht:?}"
        );
    }
}

/// Contract 1, "Meldekanal des Gate", point 1: `--gate-kanal <pfad>` only after `--meldung <pfad>` and a `--worker`,
/// directly before the start file; the seven wrong forms and every other one are `lauf.aufruf`. The forms without the
/// channel read as before, and the call of Windows ([`aufruf_lesen`]) has no channel.
#[test]
#[allow(clippy::too_many_lines)]
fn step_1_takes_the_channel_of_the_gate_only_right_before_the_start_file_after_the_report() {
    use crate::aufruf::Aufruf;
    let os = |w: &[&str]| -> Vec<OsString> { w.iter().map(OsString::from).collect() };
    let m = "/srv/beispiel/m.sock";
    let g = "/srv/beispiel/gate.sock";
    let s = "/srv/beispiel/start.json";
    let sechs = os(&["--meldung", m, "--gate-kanal", g, s]);
    assert_eq!(
        aufruf_mit_kanal_lesen(&sechs),
        Ok(Aufruf {
            meldung: Some(Path::new(m)),
            worker: false,
            gate_kanal: Some(Path::new(g)),
            mcp_hub: None,
            startdatei: &sechs[4],
        })
    );
    let sieben = os(&["--meldung", m, "--worker", "--gate-kanal", g, s]);
    assert_eq!(
        aufruf_mit_kanal_lesen(&sieben),
        Ok(Aufruf {
            meldung: Some(Path::new(m)),
            worker: true,
            gate_kanal: Some(Path::new(g)),
            mcp_hub: None,
            startdatei: &sieben[5],
        })
    );
    // without the channel the forms of before, with no channel
    for (args, meldung, worker) in [
        (os(&[s]), None, false),
        (os(&["--meldung", m, s]), Some(Path::new(m)), false),
        (
            os(&["--meldung", m, "--worker", s]),
            Some(Path::new(m)),
            true,
        ),
    ] {
        let a = aufruf_mit_kanal_lesen(&args).expect("valid");
        assert_eq!(
            a,
            Aufruf {
                meldung,
                worker,
                gate_kanal: None,
                mcp_hub: None,
                startdatei: args.last().expect("start file"),
            }
        );
        assert_eq!(
            aufruf_lesen(&args),
            Ok((meldung, worker, args.last().expect("start file")))
        );
    }
    // Windows reads no channel
    assert_eq!(aufruf_lesen(&sechs), Err(Fehler::Aufruf));
    assert_eq!(aufruf_lesen(&sieben), Err(Fehler::Aufruf));
    // the path: absolute, normal, at most 100 bytes
    let hundert = format!("/{}", "a".repeat(99));
    assert_eq!(
        aufruf_mit_kanal_lesen(&os(&["--meldung", m, "--gate-kanal", &hundert, s]))
            .map(|a| a.gate_kanal),
        Ok(Some(Path::new(&hundert)))
    );
    let hunderteins = format!("/{}", "a".repeat(100));
    let lang_ordner = format!("/{}/g", "b".repeat(98));
    for schlecht in [
        // without --meldung
        &["--gate-kanal", g, s][..],
        &["--worker", "--gate-kanal", g, s][..],
        // after the start file
        &["--meldung", m, s, "--gate-kanal", g][..],
        &[s, "--gate-kanal", g][..],
        // before --meldung
        &["--gate-kanal", g, "--meldung", m, s][..],
        &["--gate-kanal", g, "--meldung", m, "--worker", s][..],
        // between --meldung <pfad> and --worker
        &["--meldung", m, "--gate-kanal", g, "--worker", s][..],
        // a relative path, or one that is not normal or too long
        &["--meldung", m, "--gate-kanal", "gate.sock", s][..],
        &["--meldung", m, "--gate-kanal", "./gate.sock", s][..],
        &["--meldung", m, "--gate-kanal", "", s][..],
        &["--meldung", m, "--gate-kanal", "/", s][..],
        &["--meldung", m, "--gate-kanal", "/a//gate.sock", s][..],
        &["--meldung", m, "--gate-kanal", "/a/../gate.sock", s][..],
        &["--meldung", m, "--gate-kanal", "/a/./gate.sock", s][..],
        &["--meldung", m, "--gate-kanal", "/a/gate.sock/", s][..],
        &["--meldung", m, "--gate-kanal", "/a/g\nate.sock", s][..],
        &["--meldung", m, "--gate-kanal", &hunderteins, s][..],
        &["--meldung", m, "--gate-kanal", &lang_ordner, s][..],
        &["--meldung", m, "--worker", "--gate-kanal", "gate.sock", s][..],
        // without a value
        &["--meldung", m, "--gate-kanal", s][..],
        &["--meldung", m, "--gate-kanal"][..],
        &["--meldung", m, "--worker", "--gate-kanal", s][..],
        &["--gate-kanal"][..],
        &["--gate-kanal", s][..],
        // twice
        &["--meldung", m, "--gate-kanal", g, "--gate-kanal", g, s][..],
        &[
            "--meldung",
            m,
            "--worker",
            "--gate-kanal",
            g,
            "--gate-kanal",
            g,
            s,
        ][..],
        // an option in the place of the start file or of a path
        &["--meldung", m, "--gate-kanal", g, "--worker"][..],
        &["--meldung", m, "--gate-kanal", g, "--meldung"][..],
        &["--meldung", m, "--gate-kanal", g, "--gate-kanal"][..],
        &["--meldung", m, "--worker", "--gate-kanal", g, "--worker"][..],
        &["--meldung", m, "--worker", "--gate-kanal", g, "--meldung"][..],
        &[
            "--meldung",
            m,
            "--worker",
            "--gate-kanal",
            g,
            "--gate-kanal",
        ][..],
        &["--meldung", m, "--worker", "--gate-kanal"][..],
        &["--meldung", m, "--worker", "--worker", "--gate-kanal", g, s][..],
        // another spelling, or the report path relative
        &["--meldung", m, "--gate-kanal=/srv/beispiel/gate.sock", s][..],
        &["--meldung", m, "--Gate-kanal", g, s][..],
        &["--meldung", m, "--melden", g, s][..],
        &["--meldung", "m.sock", "--gate-kanal", g, s][..],
        &["--meldung", "m.sock", "--worker", "--gate-kanal", g, s][..],
        &["--melden", m, "--gate-kanal", g, s][..],
        &["--melden", m, "--worker", "--gate-kanal", g, s][..],
        &["--meldung", m, "--Worker", "--gate-kanal", g, s][..],
    ] {
        assert_eq!(
            aufruf_mit_kanal_lesen(&os(schlecht)),
            Err(Fehler::Aufruf),
            "{schlecht:?}"
        );
        assert_eq!(
            aufruf_lesen(&os(schlecht)),
            Err(Fehler::Aufruf),
            "{schlecht:?}"
        );
    }
}

// ---- the steps with a world of their own ---------------------------------------------------------------------------
//
// The delivered build reads its configuration below `/etc`, so the steps after step 2 run here on a world of the test:
// a configuration, the settings, a start file and stand-ins for the children. The trampoline is a shell script that
// replaces itself by the program (the real one binds itself to the parent, which `tests/trampolin.rs` checks).

/// Settings of version 2 with a cloud route (one bound and one unbound target) and a local route.
const EINST: &str = r#"{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[{"host":"api.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":true,"pfade":[{"methode":"GET","pfad":"/copilot_internal/*"}]},{"host":"telemetry.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":false,"pfade":[{"methode":"POST","pfad":"/telemetry"}]}]},{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:11434/v1","modell":"qwen3:8b","netzziele":[]}],"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

/// The stand-in of the trampoline: the watcher sleeps, every other call becomes the program.
const TRAMPOLIN: &str =
    "#!/bin/sh\nif [ \"$1\" = \"--wache\" ]; then exec /bin/sleep 30; fi\nshift 2\nexec \"$@\"\n";

/// The stand-in of a child: writes its arguments next to itself, gives the ready line and sleeps.
const KIND: &str = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.args\"\nprintf '{\"bereit\":true}\\n'\nexec /bin/sleep 30\n";

fn schreiben(p: &Path, text: &str, modus: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(p, text).expect("write");
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(modus)).expect("mode");
}

/// pi in the npm form of a read version (contract `start`, Z-W1; review 14.12.2026, M3): the program lies in its package
/// beside a `package.json` with name and version, and `<bin>/pi` links to it.
fn pi_schreiben(bin: &Path, text: &str) {
    let rel = "lib/node_modules/@earendil-works/pi-coding-agent";
    let paket = bin.join(rel);
    std::fs::create_dir_all(paket.join("dist")).expect("package");
    std::fs::write(
        paket.join("package.json"),
        "{\"name\":\"@earendil-works/pi-coding-agent\",\"version\":\"1.7.0\"}",
    )
    .expect("package.json");
    programm_schreiben(&paket.join("dist/cli.js"), text);
    // a world laid out again over the same folder already has the link
    let _ = std::fs::remove_file(bin.join("pi"));
    std::os::unix::fs::symlink(format!("{rel}/dist/cli.js"), bin.join("pi")).expect("link");
}

/// Writes a program that a test runs, through a helper process: this process never holds the file open for writing.
///
/// A child that another test of this process forks while the file is open for writing keeps that descriptor until its
/// `exec`; an `exec` of the file then fails with `ETXTBSY`, and the start counts as missing. The helper is a process of
/// its own, which no test forks.
fn programm_schreiben(p: &Path, text: &str) {
    let status = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "printf '%s' \"$2\" > \"$1\" && chmod 755 \"$1\"",
            "sh",
        ])
        .arg(p)
        .arg(text)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .stdin(std::process::Stdio::null())
        .status()
        .expect("helper");
    assert!(status.success(), "write {}", p.display());
}

fn ordner_0700(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(p).expect("folder");
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700)).expect("mode");
}

/// The folders, the configuration and the settings of a world below `w`; returns the path of the configuration.
/// The files of the gate of the world `w` below `gate/` (key `gate` of the configuration): the program, the policy of
/// copilot and the two shells.
fn gate_schreiben(w: &Path) {
    for d in ["gate", "gate/pi", "gate/opencode"] {
        ordner_0700(&w.join(d));
    }
    programm_schreiben(&w.join("gate/werkbank-gate"), KIND);
    schreiben(
        &w.join("gate/policy.json"),
        "{\"version\":1,\"hooks\":{}}\n",
        0o644,
    );
    for h in ["pi", "opencode"] {
        schreiben(&w.join(format!("gate/{h}/wb-gate.js")), "// probe\n", 0o644);
    }
    vorlader_schreiben(w);
}

/// The preloader of the shell of pi of the world `w` as the source file of the package, mode 0644: its sha256 is
/// [`crate::gate::PI_VORLADER_SHA256`], which the start of pi asks for.
fn vorlader_schreiben(w: &Path) {
    let quelle =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../huellen/pi/wb-gate-vorlader.cjs");
    let inhalt = std::fs::read_to_string(&quelle).expect("the preloader of the package");
    schreiben(&w.join("gate/pi/wb-gate-vorlader.cjs"), &inhalt, 0o644);
}

fn welt(w: &Path) -> PathBuf {
    for d in [
        "vault",
        "protokoll",
        "laufzeit",
        "sitzungen",
        "heim",
        "arbeit",
        "start",
        "bin",
        "einst",
        "k",
    ] {
        ordner_0700(&w.join(d));
    }
    ordner_0700(&w.join("zustand"));
    ordner_0700(&w.join("zustand/sitzungen"));
    programm_schreiben(&w.join("bin/kind"), TRAMPOLIN);
    for p in ["rangkern", "modellweg", "copilot", "claude", "such-mcp"] {
        programm_schreiben(&w.join("bin").join(p), KIND);
    }
    pi_schreiben(&w.join("bin"), KIND);
    schreiben(&w.join("einst/e.json"), EINST, 0o600);
    schreiben(&w.join("k/lokal"), "schluessel\n", 0o600);
    schreiben(&w.join("k/cloud"), "schluessel\n", 0o600);
    gate_schreiben(w);
    let t = |p: &str| w.join(p).display().to_string();
    let konfig = format!(
        r#"{{"fassung":1,"einstellungen":"{}","vault":"{}","protokoll":"{}","zustand":"{}","laufzeit":"{}","sitzungen":"{}","gespraeche":"{}","heim":"{}","path":"/usr/bin:/bin","programme":{{"rangkern":"{}","modellweg":"{}","kind":"{}","such_mcp":"{}","weiter":"/usr/lib/werkbank/einschluss-weiter"}},"harness":{{"pi":"{}","copilot":"{}","claude":"{}"}},"programmordner":["{}"],"schluessel":{{"lokal-beispiel":"{}","cloud-beispiel":"{}"}},"ca_zulassung":"offen","gate":{{"programm":"{}","copilot_policy":"{}","pi":"{}","pi_sha256":"d8e3a8658b4224a041344157bc7129a5b0e018030f4ad80f6d9dcd8836bc1d16","opencode":"{}","pi_recall":"{}"}}}}"#,
        t("einst/e.json"),
        t("vault"),
        t("protokoll"),
        t("zustand"),
        t("laufzeit"),
        t("sitzungen"),
        t("zustand/gespraeche"),
        t("heim"),
        t("bin/rangkern"),
        t("bin/modellweg"),
        t("bin/kind"),
        t("bin/such-mcp"),
        t("bin/pi"),
        t("bin/copilot"),
        t("bin/claude"),
        t("bin"),
        t("k/lokal"),
        t("k/cloud"),
        t("gate/werkbank-gate"),
        t("gate/policy.json"),
        t("gate/pi/wb-gate.js"),
        t("gate/opencode/wb-gate.js"),
        t("gate/pi/wb-recall.js"),
    );
    let pfad = w.join("lauf.json");
    schreiben(&pfad, &konfig, 0o600);
    pfad
}

/// The customer of a start in these tests: `k-beispiel` on a local route, none on a cloud route. Stage 16a of contract 1
/// blocks a cloud start with a customer while no entry in `modellklassen` exists (decision A of the orchestrator,
/// 04.12.2026); these tests check the steps after it, not the customer.
fn kunde_der_route(route: &str) -> &'static str {
    if route.starts_with("cloud") {
        "null"
    } else {
        "\"k-beispiel\""
    }
}

/// The text of a start file of the world `w`.
fn start_text(w: &Path, harness: &str, route: &str, marker: Option<&Path>) -> String {
    let marker = marker.map_or_else(String::new, |m| {
        format!(
            r#","marker":{{"liste":["M-1","M-2"],"ordner":"{}"}}"#,
            m.display()
        )
    });
    let modell = if harness == "copilot" {
        "claude-sonnet-5.5"
    } else {
        "qwen3:8b"
    };
    let kunde = kunde_der_route(route);
    format!(
        r#"{{"fassung":1,"sitzung":"s-1","harness":"{harness}","modell":"{modell}","route":"{route}","kunde":{kunde},"arbeitsordner":"{}"{marker}}}"#,
        w.join("arbeit").display()
    )
}

/// A checked start of the world `w`, built without the checks of steps 2 to 5 (those have tests of their own below).
fn lage(w: &Path, harness: &str, route: &str, marker: Option<&Path>) -> Lage {
    let konfig = crate::konfig::lesen_datei(&welt(w)).expect("configuration");
    Lage {
        start: start::lesen_datei_nach(
            start_text(w, harness, route, marker).as_bytes(),
            start::Pfadform::Posix,
        )
        .expect("start file"),
        einst: einstellungen::lesen(EINST.as_bytes()).expect("settings"),
        konfig,
        startordner: w.join("start"),
        ordner: w.join("arbeit"),
        fortsetzung: None,
        denkt: false,
        gate_kanal: None,
        mcp_hub: None,
        mcp_shim: None,
        firma: None,
    }
}

#[cfg(target_os = "linux")]
fn route<'a>(l: &'a Lage, name: &str) -> &'a Route {
    l.einst.route(name).expect("route")
}

fn strings(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| (*s).to_owned()).collect()
}

/// A child through the stand-in trampoline: `sh -c <skript>`.
fn kind_von(l: &Lage, skript: &str) -> Kind {
    kind::starten(
        &l.konfig.programme.kind,
        Path::new("/bin/sh"),
        &strings(&["-c", skript]),
        BEREIT_FRIST,
    )
    .expect("child")
}

fn lebt(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
        s.rsplit_once(") ")
            .is_some_and(|(_, r)| !r.starts_with('Z'))
    })
}

const SCHLAEFT: &str = "printf '{\"bereit\":true}\\n'; exec /bin/sleep 30";

#[test]
fn a_program_is_executable_when_it_is_a_file_with_one_execute_bit() {
    let o = crate::testhilfe::Ordner::neu("ausfuehrbar");
    let p = o.0.join("p");
    for (modus, gut) in [
        (0o644, false),
        (0o600, false),
        (0o700, true),
        (0o610, true),
        (0o601, true),
        (0o111, true),
    ] {
        schreiben(&p, "x", modus);
        assert_eq!(ausfuehrbar(&p), gut, "{modus:o}");
    }
    assert!(!ausfuehrbar(&o.0), "a folder");
    assert!(!ausfuehrbar(&o.0.join("fehlt")));
}

#[test]
fn the_program_of_step_6_is_the_starter_or_in_the_test_build_bwrap() {
    let o = crate::testhilfe::Ordner::neu("programm");
    let l = lage(&o.0, "pi", "lokal-beispiel", None);
    let erwartet = if cfg!(feature = "pruefbau") {
        PathBuf::from(einschluss::BWRAP_PFAD)
    } else {
        PathBuf::from(einschluss::starter::STARTER_PFAD)
    };
    assert_eq!(einschluss_programm(&l.konfig), erwartet);
}

#[test]
fn the_socket_folder_is_made_once_and_its_longest_path_fits_sun_path() {
    let o = crate::testhilfe::Ordner::neu("sockel");
    let mut l = lage(&o.0, "pi", "lokal-beispiel", None);
    let s = socket_ordner(&l).expect("socket folder");
    assert_eq!(s, o.0.join("laufzeit/s-1"));
    let st = std::fs::symlink_metadata(&s).expect("made");
    assert!(st.is_dir());
    assert_eq!(socket_ordner(&l), Err(Fehler::SucheFehlt), "made once");
    // a run folder whose longest socket path has exactly the limit, and one byte more
    let rest = "/s-1/modell.sock".len();
    for (extra, gut) in [(0, true), (1, false)] {
        let basis = o.0.join("l");
        let n = SOCKET_MAX + extra - rest - basis.as_os_str().len();
        let laufzeit = PathBuf::from(format!("{}{}", basis.display(), "x".repeat(n)));
        std::fs::create_dir_all(&laufzeit).expect("run folder");
        l.konfig.laufzeit.clone_from(&laufzeit);
        assert_eq!(
            laufzeit.join("s-1/modell.sock").as_os_str().len(),
            SOCKET_MAX + extra
        );
        assert_eq!(socket_ordner(&l).is_ok(), gut, "{extra}");
    }
}

#[test]
fn the_arguments_of_the_search_process_and_of_the_model_path() {
    let basis = crate::testhilfe::Ordner::neu("argumente");
    let w = &basis.0;
    let pfad = |p: &str| w.join(p).display().to_string();
    let l = lage(w, "pi", "lokal-beispiel", None);
    let sock = w.join("s.sock");
    assert_eq!(
        such_argumente(&l, &sock),
        vec![
            "sitzung".to_owned(),
            pfad("vault"),
            "--socket".to_owned(),
            pfad("s.sock"),
            "--route".to_owned(),
            "lokal-beispiel".to_owned(),
            "--sitzung".to_owned(),
            "s-1".to_owned(),
            "--einstellungen".to_owned(),
            pfad("einst/e.json"),
            "--protokoll".to_owned(),
            pfad("protokoll"),
            "--socket-rechte".to_owned(),
            "0600".to_owned(),
            "--kunde".to_owned(),
            "k-beispiel".to_owned(),
        ]
    );
    // a start without a customer leaves `--kunde` out (contract 4, "Kunde der Sitzung")
    let ohne = lage(w, "pi", "cloud-beispiel", None);
    let such = such_argumente(&ohne, &sock);
    assert_eq!(such.len(), 14);
    assert!(!such.iter().any(|a| a == "--kunde"));
    assert_eq!(
        modellweg_basis(&l, "openai-lokal", &sock),
        vec![
            "--betriebsart".to_owned(),
            "openai-lokal".to_owned(),
            "--socket".to_owned(),
            pfad("s.sock"),
            "--socket-rechte".to_owned(),
            "0600".to_owned(),
            "--sitzung".to_owned(),
            "s-1".to_owned(),
            "--route".to_owned(),
            "lokal-beispiel".to_owned(),
            "--protokoll".to_owned(),
            pfad("protokoll"),
        ]
    );
    assert_eq!(marker_optionen(&l.start, "suche"), Vec::<String>::new());
    let z = w.join("zaehl");
    let mit = lage(w, "pi", "lokal-beispiel", Some(&z));
    let optionen = vec![
        "--probelauf".to_owned(),
        "--marker".to_owned(),
        "M-1,M-2".to_owned(),
        "--marker-zaehlung".to_owned(),
        format!("{}/s-1.suche.json", z.display()),
    ];
    assert_eq!(marker_optionen(&mit.start, "suche"), optionen);
    let such = such_argumente(&mit, &sock);
    assert_eq!(such[14..16], ["--kunde", "k-beispiel"]);
    assert_eq!(such[16..], optionen[..]);
    assert_eq!(text(Path::new("/srv/beispiel/a b")), "/srv/beispiel/a b");
}

// the CA of the cloud route exists on Linux only
#[cfg(target_os = "linux")]
#[test]
fn the_cloud_route_writes_its_target_list_and_ca_and_names_them() {
    let o = crate::testhilfe::Ordner::neu("cloud");
    let w = &o.0;
    let l = lage(w, "pi", "cloud-beispiel", None);
    let sock = w.join("m.sock");
    let mut spuren = Spuren::default();
    let (args, cloud) =
        cloud_vorbereiten(&l, route(&l, "cloud-beispiel"), &sock, &mut spuren).expect("cloud");
    let liste = w.join("zustand/sitzungen/s-1.zielliste.json");
    let mut erwartet = modellweg_basis(&l, "kopf-einsetzen", &sock);
    erwartet.extend([
        "--zielliste".to_owned(),
        liste.display().to_string(),
        "--ca-schluessel".to_owned(),
        w.join("start/ca.key").display().to_string(),
        "--ca-zertifikat".to_owned(),
        w.join("start/ca.crt").display().to_string(),
    ]);
    assert_eq!(args, erwartet);
    assert!(
        cloud.is_none(),
        "no bundle for a harness other than copilot"
    );
    assert!(liste.is_file());
    assert_eq!(spuren.0, [w.join("start/ca.key"), w.join("start/ca.crt")]);
    spuren.loeschen();
    // the harness copilot gets the bundle of the enclosure: the host bundle with the certificate of the CA
    let o2 = crate::testhilfe::Ordner::neu("cloud-copilot");
    let l = lage(&o2.0, "copilot", "cloud-beispiel", None);
    let mut spuren = Spuren::default();
    let r = cloud_vorbereiten(&l, route(&l, "cloud-beispiel"), &sock, &mut spuren);
    if einschluss::Verteilung::vom_host().is_ok() {
        let (_, cloud) = r.expect("cloud");
        let bundle = cloud.expect("bundle").bundle;
        assert_eq!(bundle, o2.0.join("start/ca-bundle.pem"));
        let ca = std::fs::read(o2.0.join("start/ca.crt")).expect("ca");
        assert!(std::fs::read(&bundle).expect("bundle").ends_with(&ca));
    } else {
        assert_eq!(r.map(|_| ()), Err(Fehler::EinschlussFehlt));
    }
    spuren.loeschen();
}

// the CA of the cloud route exists on Linux only
#[cfg(target_os = "linux")]
#[test]
fn the_cloud_route_refuses_a_missing_key_a_foreign_state_folder_and_a_taken_list() {
    let o = crate::testhilfe::Ordner::neu("cloud-nein");
    let w = &o.0;
    let sock = w.join("m.sock");
    // a bound target needs the key of the route in the configuration
    let mut l = lage(w, "pi", "cloud-beispiel", None);
    l.konfig.schluessel.remove("cloud-beispiel");
    let mut spuren = Spuren::default();
    assert_eq!(
        cloud_vorbereiten(&l, route(&l, "cloud-beispiel"), &sock, &mut spuren).map(|_| ()),
        Err(Fehler::ModellwegFehlt)
    );
    // the folder of the lists must be an own folder 0700
    let l = lage(w, "pi", "cloud-beispiel", None);
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            w.join("zustand/sitzungen"),
            std::fs::Permissions::from_mode(0o755),
        )
        .expect("mode");
    }
    assert_eq!(
        cloud_vorbereiten(&l, route(&l, "cloud-beispiel"), &sock, &mut spuren).map(|_| ()),
        Err(Fehler::Zielliste)
    );
    ordner_0700(&w.join("zustand/sitzungen"));
    // a list of that session exists already
    schreiben(&w.join("zustand/sitzungen/s-1.zielliste.json"), "[]", 0o600);
    assert_eq!(
        cloud_vorbereiten(&l, route(&l, "cloud-beispiel"), &sock, &mut spuren).map(|_| ()),
        Err(Fehler::Zielliste)
    );
    assert_eq!(spuren.0, Vec::<PathBuf>::new());
}

/// Settings with one cloud route of `n` unbound targets.
#[cfg(target_os = "linux")]
fn einst_mit_zielen(n: usize) -> Einstellungen {
    let ziele: Vec<String> = (0..n)
        .map(|i| {
            format!(
                r#"{{"host":"z{i}.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":false,"pfade":[{{"methode":"GET","pfad":"/a"}}]}}"#
            )
        })
        .collect();
    let text = format!(
        r#"{{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[{}]}}],"kunden":[],"kundendaten_an_cloud":{{"vorgabe":"nie","freigaben":[]}}}}"#,
        ziele.join(",")
    );
    einstellungen::lesen(text.as_bytes()).expect("settings")
}

// the CA of the cloud route exists on Linux only
#[cfg(target_os = "linux")]
#[test]
fn the_target_list_takes_one_to_the_limit_of_targets() {
    for (n, gut) in [
        (0, false),
        (1, true),
        (crate::ziele::ZIELE_MAX, true),
        (crate::ziele::ZIELE_MAX + 1, false),
    ] {
        let o = crate::testhilfe::Ordner::neu("ziele");
        let mut l = lage(&o.0, "pi", "cloud-beispiel", None);
        let Ok(einst) = std::panic::catch_unwind(|| einst_mit_zielen(n)) else {
            // the settings themselves refuse this count: nothing for step 7a to decide
            continue;
        };
        l.einst = einst;
        let mut spuren = Spuren::default();
        let r = cloud_vorbereiten(
            &l,
            route(&l, "cloud-beispiel"),
            &o.0.join("m.sock"),
            &mut spuren,
        );
        if gut {
            assert!(r.is_ok(), "{n}");
        } else {
            assert_eq!(r.map(|_| ()), Err(Fehler::Zielliste), "{n}");
        }
        spuren.loeschen();
    }
}

#[test]
fn the_pid_files_the_known_children_and_the_end_of_the_children() {
    let o = crate::testhilfe::Ordner::neu("kinder");
    let l = lage(&o.0, "pi", "lokal-beispiel", None);
    let mut kinder = Kinder::default();
    assert_eq!(
        pids_schreiben(&l, &mut kinder),
        Err(Fehler::Intern),
        "no children yet"
    );
    kinder.suche = Some(kind_von(&l, SCHLAEFT));
    assert_eq!(
        pids_schreiben(&l, &mut kinder),
        Err(Fehler::Intern),
        "the model path is missing"
    );
    kinder.spuren.loeschen();
    kinder.modellweg = Some(kind_von(&l, SCHLAEFT));
    let s = kinder.suche.as_ref().map(Kind::pid).expect("search");
    let m = kinder
        .modellweg
        .as_ref()
        .map(Kind::pid)
        .expect("model path");
    pids_schreiben(&l, &mut kinder).expect("pid files");
    assert_eq!(
        std::fs::read_to_string(o.0.join("start/suche.pid")).expect("read"),
        format!("{s}\n")
    );
    assert_eq!(
        std::fs::read_to_string(o.0.join("start/modellweg.pid")).expect("read"),
        format!("{m}\n")
    );
    assert_eq!(kinder.spuren.0.len(), 2);
    kinder.wache = Some(77);
    assert_eq!(bekannte(&mut kinder), vec![s, m, 77]);
    kinder.beenden();
    assert!(kinder.suche.is_none() && kinder.modellweg.is_none());
    assert!(!lebt(s) && !lebt(m));
    kinder.spuren.loeschen();
}

#[cfg(target_os = "linux")]
#[test]
fn the_watcher_starts_with_both_children_and_a_session_folder() {
    let o = crate::testhilfe::Ordner::neu("wache");
    let l = lage(&o.0, "pi", "lokal-beispiel", None);
    let sockel = o.0.join("laufzeit/s-1");
    let mut kinder = Kinder::default();
    assert_eq!(wache_starten(&l, &sockel, &kinder), Err(Fehler::Intern));
    kinder.suche = Some(kind_von(&l, SCHLAEFT));
    kinder.modellweg = Some(kind_von(&l, SCHLAEFT));
    assert_eq!(
        wache_starten(&l, &sockel, &kinder),
        Err(Fehler::Intern),
        "no session folder yet"
    );
    kinder.sitzung = Some(o.0.join("sitzungen/s-1"));
    let w = wache_starten(&l, &sockel, &kinder).expect("watcher");
    // the watcher is a child of this process (the stand-in replaces itself by `sleep`, so its name says nothing)
    let stat = std::fs::read_to_string(format!("/proc/{w}/stat")).expect("watcher runs");
    let eltern = stat
        .rsplit_once(") ")
        .and_then(|(_, r)| r.split_whitespace().nth(1))
        .expect("ppid");
    assert_eq!(eltern, std::process::id().to_string());
    let _ = std::process::Command::new("kill")
        .arg(w.to_string())
        .status();
    kinder.beenden();
}

#[test]
fn the_description_names_the_harness_its_folders_and_the_exit() {
    let basis = crate::testhilfe::Ordner::neu("beschreibung");
    let w = &basis.0;
    let l = lage(w, "pi", "lokal-beispiel", None);
    let sockel = w.join("laufzeit/s-1");
    let umgebung = Umgebung {
        namen: Vec::new(),
        term: Some("xterm".to_owned()),
        xdg_cache: None,
    };
    let mut angelegt = Kinder::default();
    let b = beschreibung_bauen(&l, &umgebung, &sockel, None, None, None, &mut angelegt)
        .expect("description");
    assert_eq!(angelegt.sitzung, Some(w.join("sitzungen/s-1")));
    assert!(w.join("sitzungen/s-1/zustand").is_dir());
    // version 1: the conversation without a key and without a state folder of its own; no session option
    assert_eq!(
        std::fs::read_to_string(w.join("zustand/gespraeche/s-1/gespraech.json")).expect("file"),
        format!(
            "{{\"fassung\":1,\"harness\":\"pi\",\"arbeitsordner\":\"{}\",\"route\":\"lokal-beispiel\",\"kunde\":\"k-beispiel\",\"kennung\":null}}\n",
            w.join("arbeit").display()
        )
    );
    assert!(!w.join("zustand/gespraeche/s-1/zustand").exists());
    assert_eq!(b.zustand.host, w.join("sitzungen/s-1/zustand"));
    assert!(!b.zustand.fortsetzen);
    assert_eq!(b.zustand.gespraech, None);
    assert!(!b.argv.iter().any(|a| a.starts_with("--session")));
    assert_eq!(angelegt.umbenannt, None);
    assert_eq!(b.harness, "pi");
    assert_eq!(b.arbeitsordner, w.join("arbeit"));
    assert_eq!(b.such_socket, sockel.join("such.sock"));
    assert_eq!(b.modell_socket, Some(sockel.join("modell.sock")));
    assert_eq!(
        b.lokal_weiter,
        Some(l.konfig.programme.weiter.clone()),
        "the local route has the forwarder"
    );
    assert_eq!(b.cloud, None);
    assert_eq!(b.umgebung.term, "xterm");
    // a session that ran before: its folder exists
    let mut zweites = Kinder::default();
    assert_eq!(
        beschreibung_bauen(&l, &umgebung, &sockel, None, None, None, &mut zweites).map(|_| ()),
        Err(Fehler::SitzungBelegt)
    );
    assert_eq!(zweites.sitzung, None, "a refused name is never recorded");
    // the cloud route: no forwarder of the local route; with the bundle and the distribution the cloud exit
    let o2 = crate::testhilfe::Ordner::neu("beschreibung-cloud");
    let l = lage(&o2.0, "copilot", "cloud-beispiel", None);
    let teile = CloudTeile {
        bundle: o2.0.join("start/ca-bundle.pem"),
    };
    let mut angelegt = Kinder::default();
    let b = beschreibung_bauen(
        &l,
        &umgebung,
        &sockel,
        Some(&teile),
        Some(einschluss::Verteilung::Ubuntu),
        None,
        &mut angelegt,
    )
    .expect("description");
    assert_eq!(b.lokal_weiter, None);
    assert_eq!(b.modell_socket, None, "the cloud exit takes the socket");
    let cloud = b.cloud.expect("cloud exit");
    assert_eq!(cloud.bundle, teile.bundle);
    assert_eq!(cloud.weiterreicher, sockel.join("modell.sock"));
    // a harness program that is not executable
    let o3 = crate::testhilfe::Ordner::neu("beschreibung-nein");
    let l = lage(&o3.0, "pi", "lokal-beispiel", None);
    schreiben(&o3.0.join("bin/pi"), "x", 0o644);
    let mut angelegt = Kinder::default();
    assert_eq!(
        beschreibung_bauen(&l, &umgebung, &sockel, None, None, None, &mut angelegt).map(|_| ()),
        Err(Fehler::HarnessFehlt)
    );
    assert!(
        !o3.0.join("zustand/gespraeche/s-1").exists(),
        "a start that fails before the conversation makes none"
    );
}

/// The description of `harness` in a new world `name`, or the fault.
fn beschreibung_von(
    name: &str,
    harness: &str,
    vorher: impl FnOnce(&Path),
) -> (
    crate::testhilfe::Ordner,
    Result<einschluss::Beschreibung, Fehler>,
) {
    beschreibung_mit_kanal(name, harness, None, vorher)
}

/// [`beschreibung_von`] with the report channel of the gate `kanal` of step 1 (`--gate-kanal`).
fn beschreibung_mit_kanal(
    name: &str,
    harness: &str,
    kanal: Option<&Path>,
    vorher: impl FnOnce(&Path),
) -> (
    crate::testhilfe::Ordner,
    Result<einschluss::Beschreibung, Fehler>,
) {
    beschreibung_mit_lage(
        name,
        harness,
        |l| l.gate_kanal = kanal.map(Path::to_path_buf),
        vorher,
    )
}

/// The checked start of `harness` in the world `w`: opencode with its own world, every other harness with [`lage`].
fn lage_fuer(w: &Path, harness: &str) -> Lage {
    if harness == "opencode" {
        let konfig = welt_opencode(w);
        let start = w.join("start/start.json");
        schreiben(&start, &start_text_opencode(w, "null"), 0o600);
        let args = [start.into_os_string()];
        pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
            .unwrap_or_else(|f| panic!("{f:?}"))
    } else {
        let route = if mit_cloud_ausgang(harness) {
            "cloud-beispiel"
        } else {
            "lokal-beispiel"
        };
        lage(w, harness, route, None)
    }
}

/// The settings [`EINST`] with the block `harness` (Vertrag 2, "Fassung 2: Block `harness`").
fn einst_mit_block() -> Einstellungen {
    let text = EINST.replacen(
        r#","kundendaten_an_cloud""#,
        r#","harness":{"copilot":{"werkzeuge_ohne_rueckfrage":[]}},"kundendaten_an_cloud""#,
        1,
    );
    let e = einstellungen::lesen(text.as_bytes()).expect("settings");
    assert!(e.harness_block());
    e
}

/// [`beschreibung_von`] with the checked start changed by `anpassen` before `vorher` changes the world.
fn beschreibung_mit_lage(
    name: &str,
    harness: &str,
    anpassen: impl FnOnce(&mut Lage),
    vorher: impl FnOnce(&Path),
) -> (
    crate::testhilfe::Ordner,
    Result<einschluss::Beschreibung, Fehler>,
) {
    let o = crate::testhilfe::Ordner::neu(name);
    let w = o.0.clone();
    let mut l = lage_fuer(&w, harness);
    anpassen(&mut l);
    vorher(&w);
    let umgebung = Umgebung {
        namen: Vec::new(),
        term: None,
        xdg_cache: None,
    };
    let mut angelegt = Kinder::default();
    let teile = CloudTeile {
        bundle: w.join("start/ca-bundle.pem"),
    };
    let cloud = mit_cloud_ausgang(harness).then_some(&teile);
    let verteilung = cloud.map(|_| einschluss::Verteilung::Ubuntu);
    let b = beschreibung_bauen(
        &l,
        &umgebung,
        &w.join("laufzeit/s-9"),
        cloud,
        verteilung,
        None,
        &mut angelegt,
    );
    (o, b)
}

/// The protection of the configuration of copilot (contract 1, "Konfigurationsorte von copilot"): the two switches at the
/// end of the argv, its MCP file, its file of language servers and its settings file empty, written beside its managed
/// settings and bound read-only.
fn copilot_schutz_pruefen(b: &einschluss::Beschreibung, verwaltet: &Path) {
    assert_eq!(
        b.argv[b.argv.len() - 9..],
        [
            "--available-tools",
            "bash",
            "read_bash",
            "stop_bash",
            "list_bash",
            "such-mcp-brain_suche",
            "--excluded-tools",
            "lsp",
            "--no-experimental"
        ]
    );
    for (ort, inhalt) in [
        (".copilot/mcp-config.json", "{\"mcpServers\":{}}\n"),
        (".copilot/lsp-config.json", "{\"lspServers\":{}}\n"),
        (".copilot/settings.json", "{}\n"),
    ] {
        let d = b
            .dateien
            .iter()
            .find(|d| d.ziel == b.heim.join(ort))
            .unwrap_or_else(|| panic!("{ort}: {:?}", b.dateien));
        assert_eq!(d.quelle.parent(), verwaltet.parent(), "{ort}");
        assert_eq!(std::fs::read_to_string(&d.quelle).expect("file"), inhalt);
    }
}

/// The lock of the read tool (contract 1, "Sperre des Lesewerkzeugs"): with the block `harness` in the settings, a harness
/// whose own read tools are not switched off (here `pi`) does not start while the tool cell has forbidden places, and the
/// start ends with `lauf.harness_form: lesewerkzeug` before any conversation; copilot starts with the same settings.
/// Counter-check: without the block `pi` starts as before, with forbidden places.
#[test]
fn with_the_block_harness_only_a_harness_with_a_locked_read_tool_starts() {
    let mit_block = einst_mit_block;
    let (o, b) = beschreibung_mit_lage("lesewerkzeug-pi", "pi", |l| l.einst = mit_block(), |_| {});
    assert_eq!(
        b.map(|_| ()),
        Err(Fehler::HarnessFormUngemessen("lesewerkzeug"))
    );
    assert!(
        !o.0.join("zustand/gespraeche/s-9").exists(),
        "the refused start makes no conversation"
    );
    let (_o, b) = beschreibung_mit_lage(
        "lesewerkzeug-copilot",
        "copilot",
        |l| l.einst = mit_block(),
        |_| {},
    );
    let b = b.expect("copilot starts with the block");
    assert_ne!(b.zelle_verboten, Vec::<PathBuf>::new());
    // counter-check: the same world without the block
    let (_o, b) = beschreibung_mit_lage(
        "lesewerkzeug-pi-ohne",
        "pi",
        |l| assert!(!l.einst.harness_block()),
        |_| {},
    );
    let b = b.expect("pi starts without the block");
    assert_ne!(
        b.zelle_verboten,
        Vec::<PathBuf>::new(),
        "the cell has forbidden places"
    );
}

/// The switches of the read tools (contract 1, "Sperre des Lesewerkzeugs"): with the block `harness` pi ends its argv with
/// `--tools bash,mcp__such_mcp__brain_suche` and the configuration file of opencode begins with the entry `permission`
/// (`*` denied, only the shell and the search tool allowed); without the block neither. The lock stays: with forbidden places
/// opencode ends with `lesewerkzeug` like pi above, before any conversation.
#[test]
fn with_the_block_harness_pi_and_opencode_get_the_switches_of_their_read_tools() {
    let sperre = r#"{"permission":{"*":"deny","bash":"allow","such-mcp_brain_suche":"allow"},"#;
    for (harness, mit) in [
        ("pi", true),
        ("pi", false),
        ("opencode", true),
        ("opencode", false),
    ] {
        let ort = format!("{harness} mit Block {mit}");
        let o = crate::testhilfe::Ordner::neu(&format!("schalter-{harness}-{mit}"));
        let mut l = lage_fuer(&o.0, harness);
        if mit {
            l.einst = einst_mit_block();
        }
        assert_eq!(l.einst.harness_block(), mit, "{ort}");
        let programm = l.konfig.harness.get(harness).expect("program").clone();
        let argv = harness_argv(&l, &programm, &[]);
        let schalter = argv.iter().position(|a| a == "--tools");
        if harness == "pi" && mit {
            let i = schalter.expect("--tools");
            assert_eq!(
                argv[i..],
                ["--tools", "bash,mcp__such_mcp__brain_suche"],
                "{ort}: at the end"
            );
            assert_eq!(harness::pi_argv_ungeprueft("pi", &argv), None, "{ort}");
        } else {
            assert_eq!(schalter, None, "{ort}: {argv:?}");
        }
        let dateien = harness_dateien(&l, &o.0.join("konfig-schalter")).expect("files");
        if harness == "opencode" {
            let datei = dateien
                .iter()
                .find(|d| d.ziel.ends_with("opencode/opencode.json"))
                .expect("configuration file of opencode");
            let text = std::fs::read_to_string(&datei.quelle).expect("file");
            assert_eq!(text.starts_with(sperre), mit, "{ort}: {text}");
            assert_eq!(text.contains("\"permission\""), mit, "{ort}");
            assert!(einstellungen::json::lesen(text.as_bytes()).is_ok(), "{ort}");
        }
        for d in &dateien {
            let text = std::fs::read_to_string(&d.quelle).unwrap_or_default();
            assert!(
                !text.contains("\"permission\"") || harness == "opencode",
                "{ort}"
            );
        }
    }
    // the lock stays for opencode with the block and forbidden places
    let (o, b) = beschreibung_mit_lage(
        "lesewerkzeug-opencode",
        "opencode",
        |l| l.einst = einst_mit_block(),
        |_| {},
    );
    assert_eq!(
        b.map(|_| ()),
        Err(Fehler::HarnessFormUngemessen("lesewerkzeug"))
    );
    assert!(
        !o.0.join("zustand/gespraeche")
            .read_dir()
            .is_ok_and(|mut d| d.next().is_some()),
        "the refused start makes no conversation"
    );
    // counter-check: the same world without the block starts, and its cell has forbidden places
    let (_o, b) = beschreibung_mit_lage("lesewerkzeug-opencode-ohne", "opencode", |_| {}, |_| {});
    let b = b.expect("opencode starts without the block");
    assert_ne!(b.zelle_verboten, Vec::<PathBuf>::new());
}

#[test]
fn the_gate_of_each_harness_is_set_up_from_the_files_of_the_configuration() {
    // copilot: the policy as a data file at its fixed place, then its managed settings written for this session; the
    // argv stays
    let (o, b) = beschreibung_von("gate-copilot", "copilot", |_| {});
    let b = b.expect("description");
    let verwaltet = b.daten.get(1).map(|d| d.quelle.clone()).expect("second");
    assert_eq!(
        b.daten,
        [
            einschluss::Daten {
                quelle: o.0.join("gate/policy.json"),
                ziel: PathBuf::from("/etc/github-copilot/policy.d/wb-gate.json"),
            },
            einschluss::Daten {
                quelle: verwaltet.clone(),
                ziel: PathBuf::from("/etc/github-copilot/managed-settings.json"),
            },
        ]
    );
    assert!(
        verwaltet.starts_with(o.0.join("sitzungen")),
        "{verwaltet:?}"
    );
    assert!(
        verwaltet.ends_with("konfig/copilot-managed-settings.json"),
        "{verwaltet:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&verwaltet).expect("file"),
        harness::copilot_verwaltet(&o.0.join("bin/such-mcp"))
    );
    {
        use std::os::unix::fs::PermissionsExt;
        let modus = std::fs::metadata(&verwaltet)
            .expect("mode")
            .permissions()
            .mode();
        assert_eq!(modus & 0o777, 0o600);
    }
    assert!(!b.argv.iter().any(|a| a == "-e" || a == "--no-extensions"));
    copilot_schutz_pruefen(&b, &verwaltet);
    // pi: the shell right after the program, no data file
    let (o, b) = beschreibung_von("gate-pi", "pi", |_| {});
    let b = b.expect("description");
    assert_eq!(b.daten, []);
    assert_eq!(
        b.argv[..4],
        [
            o.0.join("bin/pi").display().to_string(),
            "--no-extensions".to_owned(),
            "-e".to_owned(),
            o.0.join("gate/pi/wb-gate.js").display().to_string(),
        ]
    );
    // opencode: its system configuration with the shell as plugin, 0600 in the folder of the configuration files
    let (o, b) = beschreibung_von("gate-opencode", "opencode", |_| {});
    let b = b.expect("description");
    let quelle = o.0.join("sitzungen/s-4/konfig/gate-opencode.json");
    assert_eq!(
        b.daten,
        [einschluss::Daten {
            quelle: quelle.clone(),
            ziel: PathBuf::from("/etc/opencode/opencode.json"),
        }]
    );
    assert_eq!(
        std::fs::read_to_string(&quelle).expect("file"),
        format!(
            "{{\"plugin\":[\"file://{}\"]}}\n",
            o.0.join("gate/opencode/wb-gate.js").display()
        )
    );
    {
        use std::os::unix::fs::PermissionsExt;
        let modus = std::fs::metadata(&quelle)
            .expect("mode")
            .permissions()
            .mode();
        assert_eq!(modus & 0o777, 0o600);
    }
    assert!(!b.argv.iter().any(|a| a == "-e"));
    // and the lock file of its configuration folder, so it does not wait for npm
    let sperre = o.0.join("sitzungen/s-4/konfig/package-lock.json");
    assert!(b.dateien.contains(&einschluss::Datei {
        quelle: sperre.clone(),
        ziel: o.0.join("heim").join(einschluss::OPENCODE_SPERRE),
    }));
    assert_eq!(
        std::fs::read_to_string(&sperre).expect("file"),
        einschluss::OPENCODE_SPERRE_INHALT
    );
}

/// claude (contract 1, "Konfigurationsorte von claude"): its managed settings with the hook of the gate are its one data
/// file, its MCP file and its empty settings file are bound read-only, and the argv names them and no adviser.
#[test]
fn claude_starts_with_its_hook_its_search_tool_and_its_protection() {
    let (o, b) = beschreibung_von("claude-einrichtung", "claude", |_| {});
    let b = b.expect("description");
    let konfig = o.0.join("sitzungen/s-1/konfig");
    let such = o.0.join("bin/such-mcp");
    assert_eq!(
        b.daten,
        [einschluss::Daten {
            quelle: konfig.join("claude-managed-settings.json"),
            ziel: PathBuf::from("/etc/claude-code/managed-settings.json"),
        }]
    );
    let heim = o.0.join("heim");
    let inhalte = [
        (
            "wb-mcp.json",
            heim.join(".claude/wb-mcp.json"),
            harness::claude_mcp(&such),
        ),
        (
            "settings.json",
            heim.join(".claude/settings.json"),
            "{}\n".to_owned(),
        ),
    ];
    let soll: Vec<einschluss::Datei> = inhalte
        .iter()
        .map(|(name, ziel, _)| einschluss::Datei {
            quelle: konfig.join(name),
            ziel: ziel.clone(),
        })
        .collect();
    assert_eq!(b.dateien, soll);
    for (name, _, inhalt) in &inhalte {
        let ist = std::fs::read_to_string(konfig.join(name)).expect("file");
        assert_eq!(&ist, inhalt, "{name}");
    }
    assert_eq!(
        std::fs::read_to_string(&b.daten[0].quelle).expect("file"),
        harness::claude_verwaltet(&such, &o.0.join("gate/werkbank-gate"))
    );
    let mcp = heim.join(".claude/wb-mcp.json").display().to_string();
    assert_eq!(
        b.argv[1..],
        [
            "--model",
            "qwen3:8b",
            "--mcp-config",
            mcp.as_str(),
            "--strict-mcp-config",
            "--setting-sources",
            "user"
        ]
    );
    assert!(b.cloud.is_some() && b.modell_socket.is_none() && b.paket.is_none());
}

/// The adviser of a checked start goes to claude as one pair; without one there is no such option (the test above).
#[test]
fn claude_gets_the_adviser_of_the_start() {
    let (_o, b) = beschreibung_mit_lage(
        "claude-berater",
        "claude",
        |l| {
            l.start = start::lesen_datei_nach(
                br#"{"fassung":2,"sitzung":"s-1","harness":"claude","modell":"claude-haiku-5-5","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/arbeit","effort":null,"name":null,"fortsetzung_von":null,"berater":"claude-opus-5-5"}"#,
                start::Pfadform::Posix,
            )
            .expect("start file");
            ordner_0700(&l.konfig.gespraeche);
        },
        |_| {},
    );
    let argv = b.expect("description").argv;
    assert_eq!(
        argv[argv.len() - 4..],
        ["--advisor", "claude-opus-5-5", "--setting-sources", "user"]
    );
}

/// The text form of a description with the path of its world `w` replaced by `W`, so two worlds compare.
fn text_ohne_welt(b: &einschluss::Beschreibung, w: &Path) -> String {
    einschluss::beschreibung_schreiben(b).replace(&w.display().to_string(), "W")
}

/// Contract 1, "Meldekanal des Gate", points 2 to 5: with the channel the description carries `gate_socket` and
/// nothing else changes, except the policy of copilot, which is the one with `--melden` in the folder of the
/// configuration files of the session (0600); without the channel the field is missing and the text has no trace of it.
#[test]
fn with_the_channel_only_the_field_and_the_policy_of_copilot_change() {
    use std::os::unix::fs::PermissionsExt;
    let kanal = Path::new("/var/tmp/wb-dienst/s-9/gate.sock");
    for harness in ["copilot", "pi", "opencode"] {
        let (o, ohne) = beschreibung_von(&format!("kanal-ohne-{harness}"), harness, |_| {});
        let ohne = ohne.expect("description");
        assert_eq!(ohne.gate_socket, None, "{harness}");
        let text_ohne = text_ohne_welt(&ohne, &o.0);
        assert!(!text_ohne.contains("gate_socket"), "{harness}");
        assert!(!text_ohne.contains("--melden"), "{harness}");
        assert!(
            !o.0.join("sitzungen/s-1/konfig/gate-copilot.json").exists()
                && !o.0.join("sitzungen/s-4/konfig/gate-copilot.json").exists(),
            "{harness}: no policy of its own without the channel"
        );
        let (m, mit) = beschreibung_mit_kanal(
            &format!("kanal-mit-{harness}"),
            harness,
            Some(kanal),
            |_| {},
        );
        let mit = mit.expect("description");
        assert_eq!(mit.gate_socket.as_deref(), Some(kanal), "{harness}");
        assert_eq!(mit.argv.len(), ohne.argv.len(), "{harness}");
        assert_eq!(mit.dateien.len(), ohne.dateien.len(), "{harness}");
        assert_eq!(
            ["s-1", "s-4"].iter().any(|s| m
                .0
                .join(format!("sitzungen/{s}/konfig/gate-copilot.json"))
                .exists()),
            harness == "copilot",
            "{harness}: the policy of its own only for copilot"
        );
        let mut zurueck = mit.clone();
        zurueck.gate_socket = None;
        if harness == "copilot" {
            // the session of the world of copilot (`lage`): `s-1`
            let quelle = m.0.join("sitzungen/s-1/konfig/gate-copilot.json");
            // the policy of its own takes the first data file; the managed settings of copilot stay its second
            // (contract 1, "Konfigurationsorte von copilot"), the same with the channel as without it
            assert_eq!(
                mit.daten,
                [
                    einschluss::Daten {
                        quelle: quelle.clone(),
                        ziel: PathBuf::from(einschluss::COPILOT_POLICY_ZIEL),
                    },
                    einschluss::Daten {
                        quelle: m
                            .0
                            .join("sitzungen/s-1/konfig")
                            .join(COPILOT_VERWALTET_NAME),
                        ziel: PathBuf::from(einschluss::COPILOT_VERWALTET_ZIEL),
                    },
                ]
            );
            assert_eq!(ohne.daten.len(), 2, "{:?}", ohne.daten);
            assert_eq!(
                std::fs::read_to_string(&quelle).expect("policy"),
                crate::gate::copilot_policy_mit_kanal()
            );
            let modus = std::fs::metadata(&quelle)
                .expect("mode")
                .permissions()
                .mode();
            assert_eq!(modus & 0o777, 0o600);
            // the policy of the installation stays as it was
            assert_eq!(
                std::fs::read(m.0.join("gate/policy.json")).expect("installation"),
                std::fs::read(o.0.join("gate/policy.json")).expect("installation")
            );
            // back without the channel: the policy of the installation, and the managed settings as they are (their
            // source lies in the world of this run; the text compares it without the world)
            zurueck.daten[0].quelle = m.0.join("gate/policy.json");
        }
        let text_zurueck = text_ohne_welt(&zurueck, &m.0);
        assert_eq!(text_zurueck, text_ohne, "{harness}");
        // the text with the channel is the one without it plus the pair right after anfordern_socket
        let text_mit = text_ohne_welt(&mit, &m.0);
        let pfad = format!(",\"gate_socket\":\"{}\"", kanal.display());
        assert_eq!(text_mit.matches(&pfad).count(), 1, "{harness}");
        assert!(
            text_mit.contains(&format!("\"anfordern_socket\":null{pfad},\"lokal_weiter\"")),
            "{harness}: {text_mit}"
        );
    }
}

/// Contract 1, "Meldekanal des Gate", point 3: the check of the policy of the installation stays; without it no start
/// with the channel either, and no session folder.
#[test]
fn with_the_channel_copilot_still_needs_the_policy_of_the_installation() {
    let kanal = Path::new("/var/tmp/wb-dienst/s-9/gate.sock");
    let (o, b) = beschreibung_mit_kanal("kanal-ohne-vorlage", "copilot", Some(kanal), |w| {
        std::fs::remove_file(w.join("gate/policy.json")).expect("remove");
    });
    assert_eq!(b, Err(Fehler::HarnessFehlt));
    assert!(o.0.join("sitzungen").is_dir());
    assert!(!o.0.join("sitzungen/s-1").exists());
}

/// A case of a missing gate: the harness, the name of the case and the change of the world.
type Fall = (&'static str, &'static str, fn(&Path));

#[test]
fn a_start_without_its_gate_ends_as_harness_missing_and_makes_no_session() {
    use std::os::unix::fs::PermissionsExt;
    let faelle: [Fall; 12] = [
        ("claude", "programm fehlt", |w| {
            std::fs::remove_file(w.join("gate/werkbank-gate")).expect("remove");
        }),
        ("claude", "programm fuer andere schreibbar", |w| {
            std::fs::set_permissions(
                w.join("gate/werkbank-gate"),
                std::fs::Permissions::from_mode(0o777),
            )
            .expect("mode");
        }),
        ("copilot", "policy fehlt", |w| {
            std::fs::remove_file(w.join("gate/policy.json")).expect("remove");
        }),
        ("pi", "huelle fehlt", |w| {
            std::fs::remove_file(w.join("gate/pi/wb-gate.js")).expect("remove");
        }),
        ("opencode", "huelle fehlt", |w| {
            std::fs::remove_file(w.join("gate/opencode/wb-gate.js")).expect("remove");
        }),
        ("pi", "programm fehlt", |w| {
            std::fs::remove_file(w.join("gate/werkbank-gate")).expect("remove");
        }),
        ("copilot", "programm nicht ausfuehrbar", |w| {
            std::fs::set_permissions(
                w.join("gate/werkbank-gate"),
                std::fs::Permissions::from_mode(0o644),
            )
            .expect("mode");
        }),
        ("pi", "huelle mit anderer sha256", |w| {
            schreiben(&w.join("gate/pi/wb-gate.js"), "// probe 2\n", 0o644);
        }),
        ("pi", "huelle groesser als die Grenze", |w| {
            let mut gross = "// probe\n".to_owned();
            gross.push_str(&" ".repeat(usize::try_from(crate::gate::HUELLE_MAX).expect("size")));
            schreiben(&w.join("gate/pi/wb-gate.js"), &gross, 0o644);
        }),
        ("pi", "huelle fuer andere schreibbar", |w| {
            std::fs::set_permissions(
                w.join("gate/pi/wb-gate.js"),
                std::fs::Permissions::from_mode(0o666),
            )
            .expect("mode");
        }),
        ("opencode", "huelle ist ein Verweis", |w| {
            let h = w.join("gate/opencode/wb-gate.js");
            std::fs::rename(&h, w.join("gate/echt.js")).expect("rename");
            std::os::unix::fs::symlink(w.join("gate/echt.js"), &h).expect("link");
        }),
        ("copilot", "policy ist ein Ordner", |w| {
            std::fs::remove_file(w.join("gate/policy.json")).expect("remove");
            std::fs::create_dir(w.join("gate/policy.json")).expect("folder");
        }),
    ];
    for (i, (harness, fall, vorher)) in faelle.into_iter().enumerate() {
        let (o, b) = beschreibung_von(&format!("gate-nein-{i}"), harness, vorher);
        assert_eq!(
            b.map(|_| ()),
            Err(Fehler::HarnessFehlt),
            "{harness}: {fall}"
        );
        assert!(
            !o.0.join(if harness == "opencode" {
                "sitzungen/s-4"
            } else {
                "sitzungen/s-1"
            })
            .exists(),
            "{harness}: {fall}: no session folder"
        );
    }
    // claude needs the gate program, which its managed settings name, and no other file of the gate
    let o = crate::testhilfe::Ordner::neu("gate-claude");
    let w = &o.0;
    let l = lage(w, "pi", "lokal-beispiel", None);
    for rest in ["gate/pi", "gate/opencode"] {
        std::fs::remove_dir_all(w.join(rest)).expect("remove");
    }
    assert!(gate_bereit(&l.konfig.gate, "claude"));
    assert!(!gate_bereit(&l.konfig.gate, "pi"));
    std::fs::remove_file(w.join("gate/werkbank-gate")).expect("remove");
    assert!(!gate_bereit(&l.konfig.gate, "claude"));
}

/// Condition 6 of the channel of the mark: pi starts only with its preloader next to the shell, a regular file of the
/// sha256 [`crate::gate::PI_VORLADER_SHA256`]. A changed, missing or linked preloader ends the start like a missing gate.
#[test]
fn pi_starts_only_with_the_preloader_of_the_package() {
    let o = crate::testhilfe::Ordner::neu("gate-vorlader");
    let w = &o.0;
    let l = lage(w, "pi", "lokal-beispiel", None);
    let vorlader = w.join("gate/pi/wb-gate-vorlader.cjs");
    assert!(
        gate_bereit(&l.konfig.gate, "pi"),
        "the preloader of the package"
    );
    let inhalt = std::fs::read_to_string(&vorlader).expect("preloader");
    schreiben(&vorlader, &format!("{inhalt}// x\n"), 0o644);
    assert!(!gate_bereit(&l.konfig.gate, "pi"), "another sha256");
    assert!(gate_bereit(&l.konfig.gate, "claude"));
    std::fs::remove_file(&vorlader).expect("remove");
    assert!(!gate_bereit(&l.konfig.gate, "pi"), "missing");
    let echt = w.join("vorlader-echt.cjs");
    schreiben(&echt, &inhalt, 0o644);
    std::os::unix::fs::symlink(&echt, &vorlader).expect("link");
    assert!(
        !gate_bereit(&l.konfig.gate, "pi"),
        "a link to the right content"
    );
}

/// The recall shell of pi of the world `w` as the source file of the package, mode 0644.
fn recall_schreiben(w: &Path) {
    let quelle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../huellen/pi/wb-recall.js");
    let inhalt = std::fs::read_to_string(&quelle).expect("the recall shell of the package");
    schreiben(&w.join("gate/pi/wb-recall.js"), &inhalt, 0o644);
}

/// The recall shell is fail-safe (B-9): with a good file of the right sha256 pi gets it as the second `-e` after the
/// shell of the gate; for a missing file, another sha256, a link or a file others can write pi starts without it,
/// never not at all. A missing shell of the gate still ends the start.
#[test]
fn pi_starts_with_the_recall_shell_only_when_its_file_and_sum_are_right() {
    use std::os::unix::fs::PermissionsExt;
    let mit = |o: &crate::testhilfe::Ordner| {
        [
            o.0.join("bin/pi").display().to_string(),
            "--no-extensions".to_owned(),
            "-e".to_owned(),
            o.0.join("gate/pi/wb-gate.js").display().to_string(),
            "-e".to_owned(),
            o.0.join("gate/pi/wb-recall.js").display().to_string(),
            "-e".to_owned(),
            "builtin:mcp".to_owned(),
            "--no-approve".to_owned(),
            "--provider".to_owned(),
        ]
    };
    let (o, b) = beschreibung_von("recall-stimmt", "pi", recall_schreiben);
    let b = b.expect("description");
    assert_eq!(b.argv[..10], mit(&o), "recall right");
    let ohne = |o: &crate::testhilfe::Ordner| {
        [
            o.0.join("bin/pi").display().to_string(),
            "--no-extensions".to_owned(),
            "-e".to_owned(),
            o.0.join("gate/pi/wb-gate.js").display().to_string(),
            "-e".to_owned(),
            "builtin:mcp".to_owned(),
            "--no-approve".to_owned(),
            "--provider".to_owned(),
        ]
    };
    let faelle: [SuchFall; 5] = [
        ("recall fehlt", |_| {}),
        ("recall anders", |w| {
            schreiben(&w.join("gate/pi/wb-recall.js"), "// anders\n", 0o644);
        }),
        ("recall fuer andere schreibbar", |w| {
            recall_schreiben(w);
            std::fs::set_permissions(
                w.join("gate/pi/wb-recall.js"),
                std::fs::Permissions::from_mode(0o666),
            )
            .expect("mode");
        }),
        ("recall ist ein Verweis", |w| {
            recall_schreiben(w);
            let r = w.join("gate/pi/wb-recall.js");
            std::fs::rename(&r, w.join("gate/recall-echt.js")).expect("rename");
            std::os::unix::fs::symlink(w.join("gate/recall-echt.js"), &r).expect("link");
        }),
        ("recall ist ein Ordner", |w| {
            std::fs::create_dir(w.join("gate/pi/wb-recall.js")).expect("folder");
        }),
    ];
    for (i, (fall, vorher)) in faelle.into_iter().enumerate() {
        let (o, b) = beschreibung_von(&format!("recall-nein-{i}"), "pi", vorher);
        let b = b.unwrap_or_else(|f| panic!("{fall}: pi starts without recall, not {f:?}"));
        assert_eq!(b.argv[..8], ohne(&o), "{fall}");
        assert!(o.0.join("sitzungen/s-1").is_dir(), "{fall}: the session");
    }
    // the shell of the gate stays required: a right recall shell does not make up for a missing one
    let (o, b) = beschreibung_von("recall-ohne-gate", "pi", |w| {
        recall_schreiben(w);
        std::fs::remove_file(w.join("gate/pi/wb-gate.js")).expect("remove");
    });
    assert_eq!(b.map(|_| ()), Err(Fehler::HarnessFehlt));
    assert!(!o.0.join("sitzungen/s-1").exists(), "no session folder");
    // a configuration without the key has no recall shell
    let o = crate::testhilfe::Ordner::neu("recall-ohne-schluessel");
    let mut l = lage(&o.0, "pi", "lokal-beispiel", None);
    recall_schreiben(&o.0);
    assert!(pi_recall_bereit(&l.konfig.gate));
    l.konfig.gate.pi_recall = None;
    assert!(!pi_recall_bereit(&l.konfig.gate));
}

/// pi gets its MCP file with the search tool of the session beside its provider file, 0600 in the folder of the
/// configuration files, bound read-only at `.pi/agent/mcp.json` of the home; no other harness gets it.
#[test]
fn pi_gets_the_mcp_file_of_the_search_read_only_beside_its_provider_file() {
    use std::os::unix::fs::PermissionsExt;
    let (o, b) = beschreibung_von("pi-mcp", "pi", |_| {});
    let b = b.expect("description");
    let quelle = o.0.join("sitzungen/s-1/konfig/mcp.json");
    assert_eq!(
        b.dateien,
        [
            einschluss::Datei {
                quelle: o.0.join("sitzungen/s-1/konfig/models.json"),
                ziel: o.0.join("heim/.pi/agent/models.json"),
            },
            einschluss::Datei {
                quelle: quelle.clone(),
                ziel: o.0.join("heim/.pi/agent/mcp.json"),
            },
            einschluss::Datei {
                quelle: o.0.join("sitzungen/s-1/konfig/settings.json"),
                ziel: o.0.join("heim/.pi/agent/settings.json"),
            },
            einschluss::Datei {
                quelle: o.0.join("sitzungen/s-1/konfig/auth.json"),
                ziel: o.0.join("heim/.pi/agent/auth.json"),
            },
        ]
    );
    // the settings of pi are empty, so they name neither `shellCommandPrefix` nor `shellPath`; its file of keys is empty,
    // so it holds no key that runs as a command
    for name in ["settings.json", "auth.json"] {
        assert_eq!(
            std::fs::read_to_string(o.0.join("sitzungen/s-1/konfig").join(name)).expect("file"),
            "{}\n"
        );
    }
    assert_eq!(
        std::fs::read_to_string(&quelle).expect("file"),
        harness::pi_mcp(&o.0.join("bin/such-mcp"))
    );
    let modus = std::fs::metadata(&quelle)
        .expect("mode")
        .permissions()
        .mode();
    assert_eq!(modus & 0o777, 0o600);
    for harness in ["copilot", "opencode"] {
        let (_o, b) = beschreibung_von(&format!("pi-mcp-nicht-{harness}"), harness, |_| {});
        let b = b.expect("description");
        assert!(
            !b.dateien
                .iter()
                .any(|d| d.ziel.ends_with(".pi/agent/mcp.json")),
            "{harness}"
        );
    }
}

/// A case of a missing program of the search tool: the name of the case and the change of the world.
type SuchFall = (&'static str, fn(&Path));

#[test]
fn a_start_without_its_search_tool_ends_as_harness_missing_and_makes_no_session() {
    fn modus(w: &Path, m: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(w.join("bin/such-mcp"), std::fs::Permissions::from_mode(m))
            .expect("mode");
    }
    let faelle: [SuchFall; 6] = [
        ("fehlt", |w| {
            std::fs::remove_file(w.join("bin/such-mcp")).expect("remove");
        }),
        ("nicht ausfuehrbar", |w| modus(w, 0o644)),
        ("nur fuer andere ausfuehrbar", |w| modus(w, 0o655)),
        ("fuer die Gruppe schreibbar", |w| modus(w, 0o775)),
        ("ist ein Verweis auf ein Programm", |w| {
            let p = w.join("bin/such-mcp");
            std::fs::rename(&p, w.join("bin/such-mcp-echt")).expect("rename");
            std::os::unix::fs::symlink(w.join("bin/such-mcp-echt"), &p).expect("link");
        }),
        ("ist ein Ordner", |w| {
            std::fs::remove_file(w.join("bin/such-mcp")).expect("remove");
            std::fs::create_dir(w.join("bin/such-mcp")).expect("folder");
        }),
    ];
    for harness in ["pi", "opencode", "copilot", "claude"] {
        let sitzung = if harness == "opencode" {
            "sitzungen/s-4"
        } else {
            "sitzungen/s-1"
        };
        for (i, (fall, vorher)) in faelle.iter().enumerate() {
            let (o, b) =
                beschreibung_von(&format!("such-mcp-nein-{harness}-{i}"), harness, *vorher);
            assert_eq!(
                b.map(|_| ()),
                Err(Fehler::HarnessFehlt),
                "{harness}: {fall}"
            );
            assert!(
                !o.0.join(sitzung).exists(),
                "{harness}: {fall}: no session folder"
            );
        }
        // the program as a regular file 0755 (or 0700) of the own user: the start goes on as before
        let gut: [fn(&Path); 2] = [|_| {}, |w| modus(w, 0o700)];
        for (i, vorher) in gut.into_iter().enumerate() {
            let (o, b) = beschreibung_von(&format!("such-mcp-ja-{harness}-{i}"), harness, vorher);
            assert_eq!(b.map(|b| b.harness), Ok(harness.to_owned()), "{harness}");
            assert!(o.0.join(sitzung).is_dir(), "{harness}: the session folder");
        }
    }
    // every harness needs the program; a name outside the table does not reach this step
    let fehlt = Path::new("/werkbank-fehlt/such-mcp");
    assert!(such_mcp_bereit(fehlt, "codex"));
    for harness in ["pi", "opencode", "copilot", "claude"] {
        assert!(!such_mcp_bereit(fehlt, harness), "{harness}");
    }
}

/// A case of the fixed version of `opencode`: the name of the case and the change of the world.
type FassungFall = (&'static str, fn(&Path));

/// The fixed version of `opencode` (contract 1, section opencode; decision of the orchestrator, 13.12.2026): the start checks
/// the sha256 of the program against the fixed sum. Red against the state before: without the key of the test build the sum is
/// the real one of 1.19.5, the small program of the world has another one, and the start ends in step 8 with 69
/// `lauf.harness_fehlt` (`schritt=8.opencode_fassung`) without a session folder; before, it started. The same holds with the
/// key for a program of the same length with one other byte, a link to the right program, a program the group may write, a
/// program that cannot be read, and a file larger than the limit. Counter probes: the right program 0755 and 0700 starts.
#[test]
fn opencode_starts_only_with_the_program_of_its_fixed_sum() {
    use std::os::unix::fs::PermissionsExt;
    fn modus(w: &Path, m: u32) {
        std::fs::set_permissions(w.join("bin/opencode"), std::fs::Permissions::from_mode(m))
            .expect("mode");
    }
    let zeile = "lauf.harness_fehlt: Harness nicht startbar (schritt=8.opencode_fassung)\n";
    let (o, b) = beschreibung_mit_lage(
        "fassung-echt",
        "opencode",
        |l| l.konfig.gate.opencode_sha256 = None,
        |_| {},
    );
    let f = b
        .map(|_| ())
        .expect_err("another program than that of the fixed sum");
    assert_eq!((f.exitcode(), f.zeile()), (69, zeile.to_owned()));
    assert!(!o.0.join("sitzungen/s-4").exists(), "no session folder");
    let faelle: [FassungFall; 5] = [
        ("ein anderes Byte bei gleicher Laenge", |w| {
            let anders = KIND.replacen("sleep 30", "sleep 31", 1);
            assert_eq!(anders.len(), KIND.len());
            programm_schreiben(&w.join("bin/opencode"), &anders);
        }),
        ("Verweis auf das richtige Programm", |w| {
            let p = w.join("bin/opencode");
            std::fs::rename(&p, w.join("bin/opencode-echt")).expect("rename");
            std::os::unix::fs::symlink(w.join("bin/opencode-echt"), &p).expect("link");
        }),
        ("fuer die Gruppe schreibbar", |w| modus(w, 0o775)),
        ("nicht lesbar", |w| modus(w, 0o311)),
        ("groesser als die Grenze", |w| {
            let p = w.join("bin/opencode");
            std::fs::OpenOptions::new()
                .write(true)
                .open(&p)
                .expect("open")
                .set_len(crate::gate::OPENCODE_MAX + 1)
                .expect("length");
        }),
    ];
    for (i, (fall, vorher)) in faelle.iter().enumerate() {
        let (o, b) = beschreibung_von(&format!("fassung-nein-{i}"), "opencode", *vorher);
        let f = b.map(|_| ()).expect_err(fall);
        assert_eq!((f.exitcode(), f.zeile()), (69, zeile.to_owned()), "{fall}");
        assert!(
            !o.0.join("sitzungen/s-4").exists(),
            "{fall}: no session folder"
        );
    }
    let gut: [fn(&Path); 2] = [|_| {}, |w| modus(w, 0o700)];
    for (i, vorher) in gut.into_iter().enumerate() {
        let (o, b) = beschreibung_von(&format!("fassung-ja-{i}"), "opencode", vorher);
        assert_eq!(b.map(|b| b.harness), Ok("opencode".to_owned()));
        assert!(o.0.join("sitzungen/s-4").is_dir(), "the session folder");
    }
    // the check alone: the fixed sum against the program and the same program with one other byte at the same length
    let o = crate::testhilfe::Ordner::neu("fassung-allein");
    let p = o.0.join("opencode");
    programm_schreiben(&p, KIND);
    let soll = formate::kette::sha256_hex(KIND.as_bytes());
    assert!(opencode_fassung_gut(&p, &soll));
    assert!(!opencode_fassung_gut(&p, crate::gate::OPENCODE_SHA256));
    programm_schreiben(&p, &KIND.replacen("sleep 30", "sleep 31", 1));
    assert!(!opencode_fassung_gut(&p, &soll));
    assert!(!opencode_fassung_gut(&o.0.join("fehlt"), &soll));
}

/// The sum of a stream (`strom_summe`): the sha256 of the bytes in pieces of 1 MiB, the same as the sha256 of all bytes at once,
/// also over the border of a piece; one byte more than the limit gives none, and one other byte at the same length another sum.
#[test]
fn the_sum_of_a_stream_is_the_sha256_of_its_bytes_up_to_the_limit() {
    assert_eq!(
        strom_summe(&b"abc"[..], 3).as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    for laenge in [0usize, 1, 1 << 20, (1 << 20) + 1, 3 * (1 << 20) + 5] {
        let daten: Vec<u8> = (0..laenge)
            .map(|i| u8::try_from(i % 251).expect("byte"))
            .collect();
        let max = u64::try_from(laenge).expect("length");
        assert_eq!(
            strom_summe(&daten[..], max),
            Some(formate::kette::sha256_hex(&daten)),
            "{laenge}"
        );
        if laenge > 0 {
            assert_eq!(strom_summe(&daten[..], max - 1), None, "{laenge}");
            let mut anders = daten.clone();
            anders[laenge / 2] ^= 1;
            assert_ne!(
                strom_summe(&anders[..], max),
                strom_summe(&daten[..], max),
                "{laenge}"
            );
        }
    }
}

#[test]
fn the_sum_of_the_shell_is_that_of_the_file_and_none_through_a_link() {
    let o = crate::testhilfe::Ordner::neu("huelle-summe");
    let datei = o.0.join("wb-gate.js");
    schreiben(&datei, "// probe\n", 0o644);
    assert_eq!(
        huelle_summe(&datei),
        Some(formate::kette::sha256_hex(b"// probe\n"))
    );
    let link = o.0.join("verweis.js");
    std::os::unix::fs::symlink(&datei, &link).expect("link");
    assert_eq!(huelle_summe(&link), None);
    assert_eq!(huelle_summe(&o.0.join("fehlt.js")), None);
}

/// The delivered build hands the pre-run of `pi` to the starter at its fixed place. Where no starter stands there (the
/// test machines; outside Linux there is no pre-run at all) the pre-run fails, and with it the start: fail closed. A
/// starter that is there refuses this description with its own line.
#[cfg(not(feature = "pruefbau"))]
#[test]
fn the_pre_run_of_the_delivered_build_fails_without_a_starter_that_runs_it() {
    let (o, b) = beschreibung_von("vorlauf-ohne-starter", "pi", |_| {});
    let b = b.expect("description");
    let l = lage(&o.0, "pi", "lokal-beispiel", None);
    let mut platz = Platz::reservieren();
    let wert = "0123456789abcdef0123456789abcdef";
    let ergebnis = kurz_fahren(&l, &mut platz, &b, Some(wert), crate::gate::VORLAUF_FRIST)
        .and_then(|ende| vorlauf_ende(ende, wert));
    assert!(
        matches!(
            ergebnis,
            Err(Fehler::HarnessFehlt | Fehler::EinschlussFehlt)
        ),
        "{ergebnis:?}"
    );
}

#[test]
fn step_6a_is_for_the_harness_copilot_alone() {
    let o = crate::testhilfe::Ordner::neu("paket");
    let u = Umgebung {
        namen: Vec::new(),
        term: None,
        xdg_cache: None,
    };
    let mut platz = Platz::reservieren();
    // another harness: nothing to extract, even with an executable copilot in the configuration
    let l = lage(&o.0, "pi", "lokal-beispiel", None);
    assert_eq!(
        paket_bereitstellen(&l, &u, &mut platz).map(|p| p.is_none()),
        Ok(true)
    );
    // copilot with a program that is no package: the form of step 6a refuses it
    let l = lage(&o.0, "copilot", "cloud-beispiel", None);
    assert!(paket_bereitstellen(&l, &u, &mut platz).is_err());
    // copilot without an executable program: left to step 8
    schreiben(&o.0.join("bin/copilot"), "x", 0o644);
    assert_eq!(
        paket_bereitstellen(&l, &u, &mut platz).map(|p| p.is_none()),
        Ok(true)
    );
}

#[test]
fn steps_1_to_5c_pass_a_valid_start_and_refuse_a_missing_folder() {
    for (harness, r) in [("pi", "lokal-beispiel"), ("copilot", "cloud-beispiel")] {
        let o = crate::testhilfe::Ordner::neu("pruefen");
        let w = &o.0;
        let konfig = welt(w);
        let start = w.join("start/start.json");
        schreiben(&start, &start_text(w, harness, r, None), 0o600);
        let args = [start.clone().into_os_string()];
        let l = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
            .unwrap_or_else(|f| panic!("{harness}: {f:?}"));
        assert_eq!(l.ordner, w.join("arbeit"));
        assert_eq!(l.startordner, w.join("start"));
        assert_eq!(l.start.route(), r);
        // the folder is gone (the mark of the first check stays; a new folder of that name is not checked here)
        std::fs::remove_dir_all(w.join("arbeit")).expect("remove");
        assert_eq!(
            pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich())).map(|_| ()),
            Err(Fehler::OrdnerFehlt),
            "{harness}"
        );
        // no configuration
        assert_eq!(
            pruefen_mit(&args, || None, || Ok(vorgabe_gleich())).map(|_| ()),
            Err(Fehler::KonfigFehlt)
        );
    }
}

/// Step 4, lock of auto: a model that carries auto as a part of its own ends the start with 69 before step 4a, so before
/// the default is read, the folder is marked or any file or child exists; `autopilot` passes.
#[test]
fn step_4_locks_every_model_with_auto_as_a_part_before_any_child() {
    for (modell, soll) in [
        ("auto", Err(Fehler::ModellAuto)),
        ("gpt-5.6-luna-free-auto", Err(Fehler::ModellAuto)),
        ("Auto", Err(Fehler::ModellAuto)),
        ("autopilot", Ok(())),
    ] {
        let o = crate::testhilfe::Ordner::neu("sperre-auto");
        let w = &o.0;
        let konfig = welt(w);
        let start = w.join("start/start.json");
        let text = start_text(w, "copilot", "cloud-beispiel", None).replacen(
            "claude-sonnet-5.5",
            modell,
            1,
        );
        schreiben(&start, &text, 0o600);
        let gelesen = std::cell::Cell::new(false);
        let l = pruefen_mit(
            &[start.into_os_string()],
            || Some(konfig.clone()),
            || {
                gelesen.set(true);
                Ok(vorgabe_gleich())
            },
        )
        .map(|_| ());
        assert_eq!(l, soll, "{modell}");
        assert_eq!(
            gelesen.get(),
            soll.is_ok(),
            "{modell}: the default is read only after the lock"
        );
        assert_eq!(
            markiert(w),
            soll.is_ok(),
            "{modell}: no folder mark before the lock"
        );
        for name in SESSIONSDATEIEN {
            assert!(!w.join("start").join(name).exists(), "{modell}: {name}");
        }
    }
}

/// The text of a start file of version 2 of the world `w` with the given `fortsetzung_von` (JSON text).
fn start_text_f2(w: &Path, fortsetzung_von: &str) -> String {
    format!(
        r#"{{"fassung":2,"sitzung":"s-4","fortsetzung_von":{fortsetzung_von},"harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"{}","effort":null,"name":null}}"#,
        w.join("arbeit").display()
    )
}

/// A conversation `gespraeche/<sitzung>` of the world `w` for `pi` in the working folder of the world.
fn gespraech_legen(w: &Path, sitzung: &str, kennung: &str) {
    ordner_0700(&w.join("zustand/gespraeche"));
    let o = w.join("zustand/gespraeche").join(sitzung);
    ordner_0700(&o);
    schreiben(
        &o.join("gespraech.json"),
        &format!(
            r#"{{"fassung":1,"harness":"pi","arbeitsordner":"{}","route":"lokal-beispiel","kunde":"k-beispiel","kennung":{kennung}}}"#,
            w.join("arbeit").display()
        ),
        0o600,
    );
}

#[test]
fn step_5d_ends_a_start_that_continues_without_a_conversation_with_66() {
    let o = crate::testhilfe::Ordner::neu("fortsetzung");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(&start, &start_text_f2(w, r#""s-1""#), 0o600);
    let args = [start.into_os_string()];
    let fehler = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
        .map(|_| ())
        .expect_err("a start that continues nothing must end at step 5d");
    assert_eq!(fehler, Fehler::FortsetzungFehlt);
    assert_eq!(
        (fehler.exitcode(), fehler.zeile().as_str()),
        (
            66,
            "lauf.fortsetzung_fehlt: Gespraech der Vorgaengersitzung fehlt\n"
        )
    );
    // with the conversation of the predecessor the check passes and carries its key; nothing is renamed yet
    let k = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b";
    gespraech_legen(w, "s-1", &format!("\"{k}\""));
    let l = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
        .unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!(
        l.fortsetzung,
        Some(gespraech::Fortsetzung {
            alt: "s-1".to_owned(),
            kennung: k.to_owned()
        })
    );
    assert!(w.join("zustand/gespraeche/s-1").is_dir());
    assert!(!w.join("zustand/gespraeche/s-4").exists());
}

#[test]
fn continuing_binds_only_the_conversation_and_never_the_settings_of_the_predecessor() {
    let o = crate::testhilfe::Ordner::neu("fortsetzen-dicht");
    let w = &o.0;
    let konfig = welt(w);
    let kennung = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b";
    gespraech_legen(w, "s-1", &format!("\"{kennung}\""));
    // the predecessor left its conversation and, at the place of a setting, a file of its own
    let alt = w.join("zustand/gespraeche/s-1/zustand");
    ordner_0700(&alt);
    schreiben(&alt.join("verlauf"), "GESPRAECH", 0o600);
    schreiben(&alt.join("settings.json"), "ABGELEGT", 0o600);
    let start = w.join("start/start.json");
    schreiben(&start, &start_text_f2(w, r#""s-1""#), 0o600);
    let args = [start.into_os_string()];
    let lage = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
        .unwrap_or_else(|f| panic!("{f:?}"));
    let umgebung = Umgebung {
        namen: Vec::new(),
        term: Some("xterm".to_owned()),
        xdg_cache: None,
    };
    let mut angelegt = Kinder::default();
    let b = beschreibung_bauen(
        &lage,
        &umgebung,
        &w.join("laufzeit/s-4"),
        None,
        None,
        None,
        &mut angelegt,
    )
    .expect("description");
    // the state folder of the harness is the empty one of the session folder, as for a new start
    assert_eq!(b.zustand.host, w.join("sitzungen/s-4/zustand"));
    assert!(
        std::fs::read_dir(&b.zustand.host)
            .expect("list")
            .next()
            .is_none()
    );
    assert!(b.zustand.fortsetzen);
    // only the folder of the conversation comes from `gespraeche`, now under the new session
    let neu = w.join("zustand/gespraeche/s-4/zustand");
    assert_eq!(b.zustand.gespraech, Some(neu.clone()));
    assert_eq!(
        std::fs::read_to_string(neu.join("verlauf")).expect("conversation"),
        "GESPRAECH"
    );
    assert_eq!(angelegt.umbenannt, Some("s-1".to_owned()));
    assert_eq!(&b.argv[b.argv.len() - 2..], ["--session", kennung]);
    // the configuration file of the installation stays the one of the session folder, read-only
    assert_eq!(
        b.dateien
            .iter()
            .map(|d| d.quelle.clone())
            .collect::<Vec<_>>(),
        [
            w.join("sitzungen/s-4/konfig/models.json"),
            w.join("sitzungen/s-4/konfig/mcp.json"),
            w.join("sitzungen/s-4/konfig/settings.json"),
            w.join("sitzungen/s-4/konfig/auth.json")
        ]
    );
}

#[test]
fn a_new_start_of_version_2_keeps_its_conversation_apart_from_the_state_folder() {
    let o = crate::testhilfe::Ordner::neu("neu-dicht");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(&start, &start_text_f2(w, "null"), 0o600);
    let args = [start.into_os_string()];
    let l = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
        .unwrap_or_else(|f| panic!("{f:?}"));
    let umgebung = Umgebung {
        namen: Vec::new(),
        term: None,
        xdg_cache: None,
    };
    let mut angelegt = Kinder::default();
    let b = beschreibung_bauen(
        &l,
        &umgebung,
        &w.join("laufzeit/s-4"),
        None,
        None,
        None,
        &mut angelegt,
    )
    .expect("description");
    assert_eq!(b.zustand.host, w.join("sitzungen/s-4/zustand"));
    assert!(!b.zustand.fortsetzen);
    assert_eq!(
        b.zustand.gespraech,
        Some(w.join("zustand/gespraeche/s-4/zustand"))
    );
    assert!(w.join("zustand/gespraeche/s-4/zustand").is_dir());
}

#[cfg(feature = "pruefbau")]
#[test]
fn step_5d_takes_a_harness_without_an_option_to_continue_as_69() {
    let o = crate::testhilfe::Ordner::neu("ohne-fortsetzen");
    let w = &o.0;
    let konfig = welt(w);
    let text = std::fs::read_to_string(&konfig).expect("configuration");
    schreiben(
        &konfig,
        &text.replacen(
            r#""ca_zulassung":"offen""#,
            r#""ca_zulassung":"offen","ohne_fortsetzen":["pi"]"#,
            1,
        ),
        0o600,
    );
    gespraech_legen(w, "s-1", r#""6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b""#);
    let start = w.join("start/start.json");
    schreiben(&start, &start_text_f2(w, r#""s-1""#), 0o600);
    let args = [start.into_os_string()];
    assert_eq!(
        pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich())).map(|_| ()),
        Err(Fehler::FortsetzungUnmoeglich)
    );
}

#[test]
fn step_5d_lets_a_new_start_of_version_2_pass() {
    let o = crate::testhilfe::Ordner::neu("neustart");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(&start, &start_text_f2(w, "null"), 0o600);
    let args = [start.into_os_string()];
    let l = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
        .unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!(l.start.fortsetzung_von(), None);
    assert_eq!(l.start.sitzung(), "s-4");
    assert_eq!(l.fortsetzung, None);
}

/// The default of the firm equal to the settings of the world.
fn vorgabe_gleich() -> Einstellungen {
    einstellungen::lesen(EINST.as_bytes()).expect("settings")
}

#[test]
fn step_4b_stops_a_cloud_route_without_a_safe_default_or_with_an_added_target() {
    let o = crate::testhilfe::Ordner::neu("vorgabe");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(
        &start,
        &start_text(w, "copilot", "cloud-beispiel", None),
        0o600,
    );
    let args = [start.clone().into_os_string()];
    let lauf = |v: Result<Einstellungen, Fehler>| {
        pruefen_mit(&args, || Some(konfig.clone()), || v).map(|_| ())
    };
    // a fault of the default stops the start with its own code: never the settings of the user in its place
    for f in [
        Fehler::VorgabeFehlt,
        Fehler::VorgabeUnsicher,
        Fehler::VorgabeKaputt,
    ] {
        assert_eq!(lauf(Err(f.clone())), Err(f));
    }
    // a default without the telemetry target: the user's file adds it
    let ohne = EINST.replacen(
        r#",{"host":"telemetry.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":false,"pfade":[{"methode":"POST","pfad":"/telemetry"}]}"#,
        "",
        1,
    );
    assert_ne!(ohne, EINST);
    assert_eq!(
        lauf(Ok(einstellungen::lesen(ohne.as_bytes()).expect("settings"))),
        Err(Fehler::VorgabeErweitert)
    );
    // a default without the route of the user: refused, never "no default, everything goes"
    let ohne_route = EINST.replacen(
        r#""schluessel":"cloud-beispiel""#,
        r#""schluessel":"cloud-anders""#,
        1,
    );
    assert_eq!(
        lauf(Ok(
            einstellungen::lesen(ohne_route.as_bytes()).expect("settings")
        )),
        Err(Fehler::VorgabeRouteFremd)
    );
    assert_eq!(lauf(Ok(vorgabe_gleich())), Ok(()));
}

#[test]
fn step_4b_compares_the_values_of_the_admins_with_the_state_read() {
    use crate::ziele::admin::Firmenstand;
    let o = crate::testhilfe::Ordner::neu("vorgabe-firma");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(
        &start,
        &start_text(w, "copilot", "cloud-beispiel", None),
        0o600,
    );
    let args = [start.into_os_string()];
    // the settings file and the default of the firm alike, and the state of the company default; the second value is the
    // classes the reader was asked with
    let lauf = |einst: &str, firma: Firmenstand| {
        schreiben(&w.join("einst/e.json"), einst, 0o600);
        let gefragt = std::cell::RefCell::new(Vec::new());
        let l = pruefen_mit_wahl(
            &args,
            || Some(konfig.clone()),
            || Ok(einstellungen::lesen(einst.as_bytes()).expect("default")),
            Some(|k: &[String]| {
                gefragt.borrow_mut().push(k.to_vec());
                firma
            }),
            None,
        )
        .map(|_| ());
        (l, gefragt.into_inner())
    };
    let klassen = vec![
        ["oeffentlich", "intern", "kundendaten"]
            .map(str::to_owned)
            .to_vec(),
    ];
    // without a value of the firm in the file: only an invalid company default ends the start
    assert_eq!(
        lauf(EINST, Firmenstand::Ungueltig),
        (Err(Fehler::VorgabeUnsicher), klassen.clone())
    );
    assert_eq!(
        lauf(EINST, Firmenstand::Unsicher),
        (Ok(()), klassen.clone())
    );
    assert_eq!(lauf(EINST, Firmenstand::Fehlt), (Ok(()), klassen.clone()));
    // the list without asking `[shell]`: it needs the switch of the firm
    let liste = EINST.replacen(
        r#","kundendaten_an_cloud""#,
        r#","harness":{"copilot":{"werkzeuge_ohne_rueckfrage":["shell"]}},"kundendaten_an_cloud""#,
        1,
    );
    assert_ne!(liste, EINST);
    let mut an = regelebenen::Stand {
        klassen: klassen[0].clone(),
        ..regelebenen::Stand::default()
    };
    an.werte.firma.insert(
        "optionen.copilot_ohne_rueckfrage".to_owned(),
        serde_json::Value::Bool(true),
    );
    assert_eq!(lauf(&liste, Firmenstand::Da(an)), (Ok(()), klassen.clone()));
    assert_eq!(
        lauf(&liste, Firmenstand::Fehlt),
        (Err(Fehler::VorgabeAdminErweitert), klassen.clone())
    );
    assert_eq!(
        lauf(&liste, Firmenstand::Unsicher),
        (Err(Fehler::VorgabeUnsicher), klassen)
    );
}

/// Steps 1 to 5d keep the state of a valid company default (`Firmenstand::Da`) for the price of step 7a (contract 8, section 8a);
/// any other state leaves no state, so step 7a hands no price.
#[test]
fn the_checked_start_keeps_the_state_of_the_company_default_only_when_it_is_there() {
    use crate::ziele::admin::Firmenstand;
    let o = crate::testhilfe::Ordner::neu("vorgabe-firma-preis");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(
        &start,
        &start_text(w, "copilot", "cloud-beispiel", None),
        0o600,
    );
    schreiben(&w.join("einst/e.json"), EINST, 0o600);
    let args = [start.into_os_string()];
    let lauf = |firma: Firmenstand| {
        pruefen_mit_wahl(
            &args,
            || Some(konfig.clone()),
            || Ok(einstellungen::lesen(EINST.as_bytes()).expect("default")),
            Some(|_: &[String]| firma),
            None,
        )
        .map(|l| l.firma)
    };
    let mut stand = regelebenen::Stand {
        klassen: ["oeffentlich", "intern", "kundendaten"]
            .map(str::to_owned)
            .to_vec(),
        ..regelebenen::Stand::default()
    };
    stand.werte.firma.insert(
        "kosten.preise".to_owned(),
        serde_json::json!({"waehrung": "EUR", "einheit": 9, "routen": {}}),
    );
    assert_eq!(lauf(Firmenstand::Da(stand.clone())), Ok(Some(stand)));
    assert_eq!(lauf(Firmenstand::Fehlt), Ok(None));
    assert_eq!(lauf(Firmenstand::Unsicher), Ok(None));
}

#[test]
fn step_4b_checks_the_whole_route_table_also_for_a_local_start() {
    let o = crate::testhilfe::Ordner::neu("vorgabe-lokal");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(&start, &start_text(w, "pi", "lokal-beispiel", None), 0o600);
    let args = [start.clone().into_os_string()];
    let lauf = |v: Result<Einstellungen, Fehler>| {
        pruefen_mit(&args, || Some(konfig.clone()), || v).map(|_| ())
    };
    assert_eq!(lauf(Err(Fehler::VorgabeFehlt)), Err(Fehler::VorgabeFehlt));
    // the default fixes another local target: the user's file must not move it
    let anderes_ziel = EINST.replacen("http://127.0.0.1:11434/v1", "http://127.0.0.1:11435/v1", 1);
    assert_ne!(anderes_ziel, EINST);
    assert_eq!(
        lauf(Ok(
            einstellungen::lesen(anderes_ziel.as_bytes()).expect("settings")
        )),
        Err(Fehler::VorgabeRouteAbweichend)
    );
    // the cloud route of the table counts as well, though the start takes the local route
    let ohne = EINST.replacen(
        r#",{"host":"telemetry.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":false,"pfade":[{"methode":"POST","pfad":"/telemetry"}]}"#,
        "",
        1,
    );
    assert_eq!(
        lauf(Ok(einstellungen::lesen(ohne.as_bytes()).expect("settings"))),
        Err(Fehler::VorgabeErweitert)
    );
    assert_eq!(lauf(Ok(vorgabe_gleich())), Ok(()));
}

/// The helper process of the cases below (see `crate::testhilfe`): one thread, descriptor 3 free.
#[test]
fn kind_fall() {
    #[cfg(target_os = "linux")]
    {
        let Some(fall) = crate::testhilfe::fall() else {
            return;
        };
        match fall.as_str() {
            "einschluss" => fall_einschluss(),
            andere => panic!("unknown case {andere}"),
        }
        crate::testhilfe::fertig();
    }
}

#[cfg(target_os = "linux")]
const KIND_FALL: &str = "ablauf::tests::kind_fall";

/// Step 6 with the place held and no inherited descriptor.
#[cfg(target_os = "linux")]
fn fall_einschluss() {
    let o = crate::testhilfe::Ordner::neu("einschluss");
    let platz = Platz::reservieren();
    assert!(platz.da());
    // descriptor 5 of the lifeline is the place's own, in the test build the reserved places of the data files, and the
    // reserved descriptor of the channel of the mark
    let leine = platz.eigene();
    let mut erwartet = vec![einschluss::LEINE_FD];
    if cfg!(feature = "pruefbau") {
        erwartet.extend(
            (0..)
                .take(einschluss::DATEN_JE_BESCHREIBUNG)
                .map(|k| einschluss::DATEN_FD + k),
        );
    }
    erwartet.push(einschluss::MARKE_FD);
    if cfg!(feature = "pruefbau") {
        erwartet.push(einschluss::profil_zelle::ZELLE_FD);
    }
    assert_eq!(leine, erwartet);
    let sh = Path::new("/bin/sh");
    let lokal = lage(&o.0, "pi", "lokal-beispiel", None);
    let r = route(&lokal, "lokal-beispiel");
    assert_eq!(einschluss_pruefen(&lokal, r, sh, &platz, &leine), Ok(None));
    assert_eq!(
        einschluss_pruefen(&lokal, r, &o.0.join("fehlt"), &platz, &leine),
        Err(Fehler::EinschlussFehlt),
        "no program"
    );
    // a descriptor of the report is the program's own; any other is inherited
    let eigen = std::fs::File::open("/dev/null").expect("null");
    let n = std::os::fd::AsRawFd::as_raw_fd(&eigen);
    assert_eq!(
        einschluss_pruefen(&lokal, r, sh, &platz, &[leine.clone(), vec![n]].concat()),
        Ok(None)
    );
    assert_eq!(
        einschluss_pruefen(&lokal, r, sh, &platz, &leine),
        Err(Fehler::EinschlussFehlt)
    );
    drop(eigen);
    // the harness copilot on the local route, and another harness on the cloud route: no distribution
    let o2 = crate::testhilfe::Ordner::neu("einschluss-2");
    let copilot_lokal = lage(&o2.0, "copilot", "lokal-beispiel", None);
    assert_eq!(
        einschluss_pruefen(&copilot_lokal, r, sh, &platz, &leine),
        Ok(None)
    );
    let o3 = crate::testhilfe::Ordner::neu("einschluss-3");
    let pi_cloud = lage(&o3.0, "pi", "cloud-beispiel", None);
    let c = route(&pi_cloud, "cloud-beispiel");
    assert_eq!(
        einschluss_pruefen(&pi_cloud, c, sh, &platz, &leine),
        Ok(None)
    );
    // copilot and claude on the cloud route: the distribution of the host
    for harness in ["copilot", "claude"] {
        let o4 = crate::testhilfe::Ordner::neu(&format!("einschluss-4-{harness}"));
        let cloud = lage(&o4.0, harness, "cloud-beispiel", None);
        let c = route(&cloud, "cloud-beispiel");
        assert_eq!(
            einschluss_pruefen(&cloud, c, sh, &platz, &leine),
            einschluss::Verteilung::vom_host()
                .map(Some)
                .map_err(|_| Fehler::EinschlussFehlt),
            "{harness}"
        );
    }
    // without the place the delivered build has no enclosure
    if !cfg!(feature = "pruefbau") {
        drop(platz);
        // descriptor 3 taken by another file: the reservation keeps nothing
        let drei = std::fs::File::open("/dev/null").expect("null");
        let ohne = Platz::reservieren();
        assert!(!ohne.da());
        assert_eq!(
            einschluss_pruefen(&lokal, r, sh, &ohne, &ohne.eigene()),
            Err(Fehler::EinschlussFehlt)
        );
        drop(drei);
    }
}

/// Step 7a: the model path of each kind of route, and the search process (the fork condition is checked once before
/// both, in `starten`).
#[cfg(target_os = "linux")]
#[test]
fn step_7a_starts_the_model_path_of_each_kind_of_route() {
    let basis = crate::testhilfe::Ordner::neu("modellweg");
    let w = &basis.0;
    let sock = w.join("m.sock");
    let l = lage(w, "pi", "lokal-beispiel", None);
    let mut spuren = Spuren::default();
    let (k, cloud) =
        modellweg_starten(&l, route(&l, "lokal-beispiel"), &sock, &mut spuren).expect("local");
    assert!(cloud.is_none());
    let args = std::fs::read_to_string(w.join("bin/modellweg.args")).expect("arguments");
    let mut erwartet = modellweg_basis(&l, "openai-lokal", &sock);
    erwartet.extend(strings(&[
        "--ziel",
        "http://127.0.0.1:11434/v1",
        "--modell",
        "qwen3:8b",
        "--schluessel-datei",
    ]));
    erwartet.push(w.join("k/lokal").display().to_string());
    assert_eq!(args.lines().collect::<Vec<_>>(), erwartet);
    k.beenden();
    let basis2 = crate::testhilfe::Ordner::neu("modellweg-cloud");
    let l = lage(&basis2.0, "pi", "cloud-beispiel", None);
    let (k, cloud) =
        modellweg_starten(&l, route(&l, "cloud-beispiel"), &sock, &mut spuren).expect("cloud");
    assert!(cloud.is_none());
    let args = std::fs::read_to_string(basis2.0.join("bin/modellweg.args")).expect("arguments");
    assert!(args.lines().any(|z| z == "kopf-einsetzen"), "{args}");
    k.beenden();
    spuren.loeschen();
    // the search process too
    let suche = such_starten(&l, &basis2.0.join("laufzeit")).expect("search process");
    let args = std::fs::read_to_string(basis2.0.join("bin/rangkern.args")).expect("arguments");
    assert_eq!(args.lines().next(), Some("sitzung"));
    suche.beenden();
}

#[cfg(target_os = "linux")]
#[test]
fn step_6_takes_the_program_the_place_the_descriptors_and_the_distribution() {
    crate::testhilfe::helfer_gut(KIND_FALL, "einschluss", "3>&-");
}

/// macOS has no enclosure and no watcher yet that ends the leftovers of a session: step 6 refuses with
/// `lauf.einschluss_fehlt` (69) before the first child, whatever else holds (the program is an executable file, the place
/// is held). Steps 6 to 8 then leave no child, no folder and no file behind. Fail closed until macOS has both.
#[cfg(target_os = "macos")]
#[test]
fn step_6_refuses_a_system_without_the_enclosure_before_any_child_exists() {
    let o = crate::testhilfe::Ordner::neu("einschluss-fremdes-system");
    let w = &o.0;
    let l = lage(w, "pi", "lokal-beispiel", None);
    let route = l.einst.route("lokal-beispiel").expect("route");
    let mut platz = Platz::reservieren();
    let leine = platz.eigene();
    let sh = Path::new("/bin/sh");
    assert!(ausfuehrbar(sh));
    assert_eq!(
        einschluss_pruefen(&l, route, sh, &platz, &leine),
        Err(Fehler::EinschlussFehlt)
    );
    assert_eq!(Fehler::EinschlussFehlt.exitcode(), 69);
    let umgebung = Umgebung {
        namen: Vec::new(),
        term: None,
        xdg_cache: None,
    };
    let mut kinder = Kinder::default();
    let mut meldung = Meldung::default();
    assert_eq!(
        starten(&l, &umgebung, &mut platz, &mut meldung, &mut kinder),
        Fehler::EinschlussFehlt
    );
    assert!(kinder.suche.is_none() && kinder.modellweg.is_none());
    assert!(kinder.ordner.is_none() && kinder.sitzung.is_none());
    assert!(kinder.wache.is_none() && kinder.halter.is_none());
    assert_eq!(kinder.spuren.0, Vec::<PathBuf>::new());
}

/// The world `w` with the harness `opencode` in the own configuration. Its program is the small program [`KIND`]; the key
/// `opencode_sha256` of the test build names its sha256, so the check of the fixed version passes (`opencode_fassung_gut`).
fn welt_opencode(w: &Path) -> PathBuf {
    let konfig = welt(w);
    programm_schreiben(&w.join("bin/opencode"), KIND);
    let text = std::fs::read_to_string(&konfig).expect("configuration");
    let mit = text
        .replacen(
            r#""harness":{"#,
            &format!(
                r#""harness":{{"opencode":"{}","#,
                w.join("bin/opencode").display()
            ),
            1,
        )
        .replacen(
            r#""gate":{"#,
            &format!(
                r#""gate":{{"opencode_sha256":"{}","#,
                formate::kette::sha256_hex(KIND.as_bytes())
            ),
            1,
        );
    schreiben(&konfig, &mit, 0o600);
    konfig
}

fn start_text_opencode(w: &Path, fortsetzung_von: &str) -> String {
    start_text_f2(w, fortsetzung_von).replacen(r#""harness":"pi""#, r#""harness":"opencode""#, 1)
}

#[test]
fn a_new_start_of_opencode_keeps_its_conversation_without_a_key_and_its_file_with_the_model() {
    let o = crate::testhilfe::Ordner::neu("opencode-neu");
    let w = &o.0;
    let konfig = welt_opencode(w);
    let start = w.join("start/start.json");
    schreiben(&start, &start_text_opencode(w, "null"), 0o600);
    let args = [start.into_os_string()];
    let lage = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
        .unwrap_or_else(|f| panic!("{f:?}"));
    let umgebung = Umgebung {
        namen: Vec::new(),
        term: None,
        xdg_cache: None,
    };
    let mut angelegt = Kinder::default();
    let b = beschreibung_bauen(
        &lage,
        &umgebung,
        &w.join("laufzeit/s-4"),
        None,
        None,
        None,
        &mut angelegt,
    )
    .expect("description");
    assert_eq!(b.harness, "opencode");
    assert_eq!(b.zustand.name, ".opencode-sitzung");
    assert_eq!(b.zustand.host, w.join("sitzungen/s-4/zustand"));
    assert_eq!(
        b.zustand.gespraech,
        Some(w.join("zustand/gespraeche/s-4/zustand"))
    );
    assert!(w.join("zustand/gespraeche/s-4/zustand").is_dir());
    // no key of a harness session: opencode takes none from outside, and no session option follows
    let text =
        std::fs::read_to_string(w.join("zustand/gespraeche/s-4/gespraech.json")).expect("file");
    assert!(
        text.contains(r#""harness":"opencode""#) && text.contains(r#""kennung":null"#),
        "{text}"
    );
    assert_eq!(
        b.argv,
        [
            w.join("bin/opencode").display().to_string(),
            "--model".to_owned(),
            "wb-lokal/qwen3:8b".to_owned()
        ]
    );
    // its configuration file, then the lock file of the gate (`gate_einrichten`)
    let datei = &b.dateien[..];
    assert_eq!(datei.len(), 2);
    assert_eq!(
        datei[1].ziel,
        w.join("heim").join(einschluss::OPENCODE_SPERRE)
    );
    assert_eq!(
        datei[0].quelle,
        w.join("sitzungen/s-4/konfig/opencode.json")
    );
    assert_eq!(
        datei[0].ziel,
        w.join("heim/.opencode-sitzung/config/opencode/opencode.json")
    );
    assert_eq!(
        std::fs::read_to_string(&datei[0].quelle).expect("file"),
        harness::opencode_konfig("qwen3:8b", None, Some(&w.join("bin/such-mcp")))
    );
}

#[test]
fn opencode_never_continues_a_conversation_and_never_restarts_silently() {
    for kennung in ["null", r#""6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b""#] {
        let o = crate::testhilfe::Ordner::neu("opencode-fort");
        let w = &o.0;
        let konfig = welt_opencode(w);
        gespraech_legen(w, "s-1", kennung);
        let g = w.join("zustand/gespraeche/s-1/gespraech.json");
        let text = std::fs::read_to_string(&g).expect("file");
        schreiben(
            &g,
            &text.replacen(r#""harness":"pi""#, r#""harness":"opencode""#, 1),
            0o600,
        );
        let start = w.join("start/start.json");
        schreiben(&start, &start_text_opencode(w, r#""s-1""#), 0o600);
        let args = [start.into_os_string()];
        assert_eq!(
            pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich())).map(|_| ()),
            Err(Fehler::FortsetzungUnmoeglich),
            "{kennung}"
        );
    }
}

#[test]
fn only_a_new_start_of_version_2_of_opencode_keeps_a_conversation_without_a_key() {
    let umgebung = Umgebung {
        namen: Vec::new(),
        term: None,
        xdg_cache: None,
    };
    // version 1 of opencode: no folder of the conversation, no session option (as every start of version 1)
    let o = crate::testhilfe::Ordner::neu("opencode-f1");
    let w = &o.0;
    let konfig = welt_opencode(w);
    let start = w.join("start/start.json");
    let f1 = format!(
        r#"{{"fassung":1,"sitzung":"s-4","harness":"opencode","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"{}"}}"#,
        w.join("arbeit").display()
    );
    schreiben(&start, &f1, 0o600);
    let args = [start.into_os_string()];
    let lage = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
        .unwrap_or_else(|f| panic!("{f:?}"));
    let mut angelegt = Kinder::default();
    let b = beschreibung_bauen(
        &lage,
        &umgebung,
        &w.join("laufzeit/s-4"),
        None,
        None,
        None,
        &mut angelegt,
    )
    .expect("description");
    assert_eq!(b.zustand.gespraech, None);
    assert!(!w.join("zustand/gespraeche/s-4/zustand").exists());
    assert_eq!(b.argv.len(), 3, "{:?}", b.argv);
    // version 2 of pi keeps its key and its session option: the branch of opencode is not taken
    let o = crate::testhilfe::Ordner::neu("pi-f2-kennung");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(&start, &start_text_f2(w, "null"), 0o600);
    let args = [start.into_os_string()];
    let lage = pruefen_mit(&args, || Some(konfig.clone()), || Ok(vorgabe_gleich()))
        .unwrap_or_else(|f| panic!("{f:?}"));
    let mut angelegt = Kinder::default();
    let b = beschreibung_bauen(
        &lage,
        &umgebung,
        &w.join("laufzeit/s-4"),
        None,
        None,
        None,
        &mut angelegt,
    )
    .expect("description");
    assert_eq!(b.argv[b.argv.len() - 2], "--session-id");
    let text =
        std::fs::read_to_string(w.join("zustand/gespraeche/s-4/gespraech.json")).expect("file");
    assert!(!text.contains(r#""kennung":null"#), "{text}");
}

/// The socket of the worker request: bound with mode 0600 in the socket folder only with a report; without one nothing.
#[cfg(unix)]
#[test]
fn the_socket_of_the_worker_request_is_bound_only_with_a_report() {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    let o = crate::testhilfe::Ordner::neu("anfr");
    assert!(anfordern_binden(&o.0, false).expect("no fault").is_none());
    assert!(
        !o.0.join(ANFORDERN_SOCKET).exists(),
        "nothing without a report"
    );
    let (pfad, _hoerer) = anfordern_binden(&o.0, true)
        .expect("bound")
        .expect("a socket");
    assert_eq!(pfad, o.0.join(ANFORDERN_SOCKET));
    let meta = std::fs::symlink_metadata(&pfad).expect("socket");
    assert!(meta.file_type().is_socket());
    assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    // a second bind at the same place fails: `lauf.intern`
    assert_eq!(anfordern_binden(&o.0, true).err(), Some(Fehler::Intern));
    assert!(ANFORDERN_SOCKET.len() <= "modell.sock".len());
}

/// The files of the log folder of the world `w`, sorted, and the text of the month file of `zeit_ms`.
fn protokoll(w: &Path, zeit_ms: i64) -> (Vec<String>, String) {
    let mut namen: Vec<String> = std::fs::read_dir(w.join("protokoll"))
        .expect("log folder")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    namen.sort();
    let monat = formate::kette::abschnitt(PROTOKOLL_QUELLE, zeit_ms).expect("month");
    let text = std::fs::read_to_string(w.join("protokoll").join(monat)).unwrap_or_default();
    (namen, text)
}

/// A fixed time of the tests (milliseconds); the month file follows from it.
const ZEIT: i64 = 1_764_000_000_000;

#[test]
fn the_hand_over_writes_one_line_with_model_and_effort_and_no_other_value() {
    let o = crate::testhilfe::Ordner::neu("argv-zeile");
    let w = &o.0;
    let l = lage(w, "copilot", "cloud-beispiel", None);
    let argv = strings(&[
        "/heim/nutzerin/bin/copilot",
        "--model",
        "claude-sonnet-5.5",
        "--reasoning-effort",
        "none",
        "-p",
        "Geheimer Prompt-Text",
        "--additional-mcp-config",
        "@/heim/nutzerin/.copilot/wb-mcp.json",
        "--session-id",
        "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b",
    ]);
    argv_protokollieren(&l, &argv, Some(ZEIT)).expect("line");
    let (namen, text) = protokoll(w, ZEIT);
    let monat = formate::kette::abschnitt("gateway", ZEIT).expect("month");
    assert_eq!(namen, [monat, "gateway.anker.jsonl".to_owned()]);
    assert_eq!(text.lines().count(), 1, "{text}");
    let mut z: serde_json::Value = serde_json::from_str(text.trim_end()).expect("json");
    assert_eq!(z["vorher"], "0".repeat(64));
    assert_eq!(
        z["zeit"],
        formate::kette::zeit_text(ZEIT).expect("time").as_str()
    );
    let o = z.as_object_mut().expect("object");
    o.remove("vorher");
    o.remove("zeit");
    assert_eq!(
        z,
        serde_json::json!({
            "aktionsname": "lauf.harness",
            "argv": "copilot --model claude-sonnet-5.5 --reasoning-effort none --additional-mcp-config --session-id",
            "effort": "none",
            "ergebnis": "vor_uebergabe",
            "fassung": 2,
            "harness": "copilot",
            "modell": "claude-sonnet-5.5",
            "route": "cloud-beispiel",
            "sitzung": "s-1",
        })
    );
    // counter check: no prompt, no path, no key of a session, no other option value
    for verboten in [
        "Geheimer", "Prompt", "nutzerin", "/heim", "6f1c2e3a", "wb-mcp",
    ] {
        assert!(!text.contains(verboten), "{verboten} in {text}");
    }
    // a second start appends a second line to the same chain
    argv_protokollieren(&l, &argv, Some(ZEIT + 1)).expect("second line");
    let (_, text) = protokoll(w, ZEIT);
    assert_eq!(text.lines().count(), 2, "{text}");
    let erste = text.lines().next().expect("first");
    let zweite: serde_json::Value =
        serde_json::from_str(text.lines().nth(1).expect("second")).expect("json");
    assert_eq!(
        zweite["vorher"],
        formate::kette::sha256_hex(erste.as_bytes()).as_str()
    );
}

#[test]
fn a_harness_without_an_effort_writes_null() {
    let o = crate::testhilfe::Ordner::neu("argv-zeile-pi");
    let w = &o.0;
    let l = lage(w, "pi", "lokal-beispiel", None);
    let argv = strings(&["/x/pi", "--provider", "wb-lokal", "--model", "qwen3:8b"]);
    argv_protokollieren(&l, &argv, Some(ZEIT)).expect("line");
    let (_, text) = protokoll(w, ZEIT);
    let z: serde_json::Value = serde_json::from_str(text.trim_end()).expect("json");
    assert_eq!(z["effort"], serde_json::Value::Null);
    assert_eq!(z["argv"], "pi --provider --model qwen3:8b");
    assert_eq!(z["modell"], "qwen3:8b");
    assert_eq!(z["route"], "lokal-beispiel");
}

/// The effort `weglassen` (contract 1, "Effort weglassen"): the line shows the form, the argv has no effort option.
#[test]
fn a_left_out_effort_shows_in_the_line() {
    let o = crate::testhilfe::Ordner::neu("argv-zeile-weglassen");
    let w = &o.0;
    let mut l = lage(w, "copilot", "cloud-beispiel", None);
    l.start = start::lesen_datei_nach(
        br#"{"fassung":2,"sitzung":"s-1","harness":"copilot","modell":"gpt-6-luna","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/arbeit","effort":"weglassen","name":null,"fortsetzung_von":null}"#,
        start::Pfadform::Posix,
    )
    .expect("start file");
    assert_eq!(start::effort(&l.start, &l.einst), None);
    let argv = strings(&["/x/copilot", "--model", "gpt-6-luna"]);
    argv_protokollieren(&l, &argv, Some(ZEIT)).expect("line");
    let (_, text) = protokoll(w, ZEIT);
    let z: serde_json::Value = serde_json::from_str(text.trim_end()).expect("json");
    assert_eq!(z["effort"], "weglassen");
    assert_eq!(z["argv"], "copilot --model gpt-6-luna");
    assert_eq!(z["modell"], "gpt-6-luna");
}

#[test]
fn without_the_line_there_is_no_hand_over() {
    // the log folder is a file: the line cannot be written, the code is lauf.protokoll and nothing is made
    let o = crate::testhilfe::Ordner::neu("argv-zeile-kaputt");
    let w = &o.0;
    let l = lage(w, "copilot", "cloud-beispiel", None);
    let argv = strings(&["/x/copilot", "--model", "m"]);
    std::fs::remove_dir_all(w.join("protokoll")).expect("remove");
    schreiben(&w.join("protokoll"), "KEIN-ORDNER\n", 0o600);
    assert_eq!(
        argv_protokollieren(&l, &argv, Some(ZEIT)),
        Err(Fehler::Protokoll)
    );
    // no clock: the same code, and no file
    let o = crate::testhilfe::Ordner::neu("argv-zeile-uhr");
    let w = &o.0;
    let l = lage(w, "copilot", "cloud-beispiel", None);
    assert_eq!(argv_protokollieren(&l, &argv, None), Err(Fehler::Protokoll));
    assert_eq!(protokoll(w, ZEIT).0, Vec::<String>::new());
    // a broken chain (last line without LF): fail closed, the file stays as it was
    let monat = formate::kette::abschnitt("gateway", ZEIT).expect("month");
    schreiben(&w.join("protokoll").join(&monat), "{\"halb\":", 0o600);
    assert_eq!(
        argv_protokollieren(&l, &argv, Some(ZEIT)),
        Err(Fehler::Protokoll)
    );
    assert_eq!(protokoll(w, ZEIT).1, "{\"halb\":");
}

#[test]
fn the_clock_of_the_line_is_now_in_milliseconds() {
    let vorher = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_millis();
    let ist = jetzt_ms().expect("clock");
    let nachher = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_millis();
    let ist = u128::try_from(ist).expect("positive");
    assert!(vorher <= ist && ist <= nachher, "{vorher} {ist} {nachher}");
}

// ---- step 4b of a worker: the model list (contract modellwahl) ------------------------------------------------------

/// A valid list of `harness` measured now with the entries `modelle` (JSON text of the contract).
fn liste_jetzt(harness: &str, modelle: &str, alter_ms: i64) -> modellwahl::Liste {
    let (anbieter, quelle) = if harness == "copilot" {
        ("copilot", "halter-get-models")
    } else {
        ("wb-lokal", "lokal-api-tags")
    };
    let zeit = jetzt_ms().expect("clock") - alter_ms;
    modellwahl::lesen(
        format!(
            r#"{{"fassung":1,"harness":"{harness}","anbieter":"{anbieter}","quelle":"{quelle}","stand":"gemessen","grund":null,"gemessen_ms":{zeit},"verworfen":0,"abgeschnitten":false,"modelle":[{modelle}]}}"#
        )
        .as_bytes(),
    )
    .expect("valid list")
}

const SONNET_JA: &str =
    r#"{"modell":"claude-sonnet-5.5","verfuegbar":"ja","grund":null,"efforts":["none","low"]}"#;
const SONNET_NEIN: &str = r#"{"modell":"claude-sonnet-5.5","verfuegbar":"nein","grund":"picker_aus","efforts":["none","low"]}"#;
const ANDERES_JA: &str =
    r#"{"modell":"gpt-6-luna","verfuegbar":"ja","grund":null,"efforts":["none","low"]}"#;
const QWEN_DENKT: &str = r#"{"modell":"qwen3:8b","verfuegbar":"ja","grund":null,"efforts":["off","minimal","low","medium","high"]}"#;
const QWEN_OFF: &str = r#"{"modell":"qwen3:8b","verfuegbar":"ja","grund":null,"efforts":["off"]}"#;

/// Steps 1 to 5d of a worker with the list `liste` in the world `w` for `harness` on `route`; the second value is whether
/// the source was asked.
fn als_worker(
    w: &Path,
    start_text: &str,
    liste: Option<&modellwahl::Liste>,
    einst: &str,
) -> (Result<Lage, Fehler>, bool) {
    let konfig = welt(w);
    schreiben(&w.join("einst/e.json"), einst, 0o600);
    let start = w.join("start/start.json");
    schreiben(&start, start_text, 0o600);
    let args = [start.into_os_string()];
    let gefragt = std::cell::Cell::new(false);
    let quelle = |s: &Startdatei, r: &Route, k: &Konfig, jetzt: i64| {
        gefragt.set(true);
        // the source gets the start, its route, the own configuration and the clock of now
        assert_eq!(r.schluessel(), s.route());
        assert_eq!(k.heim, w.join("heim"));
        let d = jetzt_ms().expect("clock") - jetzt;
        assert!((0..60_000).contains(&d), "{d}");
        liste.cloned()
    };
    let l = pruefen_mit_wahl(
        &args,
        || Some(konfig.clone()),
        || Ok(vorgabe_gleich()),
        KEINE_FIRMA,
        Some(&quelle),
    );
    (l, gefragt.get())
}

/// The folder mark of step 5b exists after the check.
fn markiert(w: &Path) -> bool {
    std::fs::read_to_string(w.join("zustand/ordnermarken.json"))
        .is_ok_and(|t| t.contains(&w.join("arbeit").display().to_string()))
}

#[test]
fn step_4b_lets_a_worker_pass_only_with_a_waehlbar_model_and_effort() {
    let fall = |name: &str, harness: &str, route: &str, liste: Option<modellwahl::Liste>| {
        let o = crate::testhilfe::Ordner::neu(name);
        let w = o.0.clone();
        let (l, gefragt) = als_worker(
            &w,
            &start_text(&w, harness, route, None),
            liste.as_ref(),
            EINST,
        );
        assert!(gefragt, "{name}: the source is asked");
        let ergebnis = l.map(|l| l.denkt);
        (ergebnis, markiert(&w), o)
    };
    // copilot: the model is waehlbar, the fallback effort none is neutral
    let (e, mark, _o) = fall(
        "w-gut",
        "copilot",
        "cloud-beispiel",
        Some(liste_jetzt("copilot", SONNET_JA, 0)),
    );
    assert_eq!((e, mark), (Ok(true), true));
    // no list, a list too old, a list from the future: nicht geprueft; no folder mark (step 5b is after 4b)
    for (name, liste) in [
        ("w-keine", None),
        (
            "w-alt",
            Some(liste_jetzt(
                "copilot",
                SONNET_JA,
                modellwahl::HOECHSTDAUER_MS + 60_000,
            )),
        ),
        (
            "w-zukunft",
            Some(liste_jetzt("copilot", SONNET_JA, -60_000)),
        ),
        ("w-fremd", Some(liste_jetzt("pi", QWEN_DENKT, 0))),
    ] {
        let (e, mark, _o) = fall(name, "copilot", "cloud-beispiel", liste);
        assert_eq!(
            (e, mark),
            (Err(Fehler::ModellwahlNichtGeprueft), false),
            "{name}"
        );
    }
    // the model is not available, or not in the list, or no entry is waehlbar
    for (name, modelle) in [
        ("w-nein", format!("{SONNET_NEIN},{ANDERES_JA}")),
        ("w-fehlt", ANDERES_JA.to_owned()),
        ("w-keine-waehlbar", SONNET_NEIN.to_owned()),
    ] {
        let (e, mark, _o) = fall(
            name,
            "copilot",
            "cloud-beispiel",
            Some(liste_jetzt("copilot", &modelle, 0)),
        );
        assert_eq!(
            (e, mark),
            (Err(Fehler::ModellNichtWaehlbar), false),
            "{name}"
        );
    }
    // pi: a model that thinks gives the provider file "reasoning": true, one with off alone does not
    let (e, mark, _o) = fall(
        "w-pi-denkt",
        "pi",
        "lokal-beispiel",
        Some(liste_jetzt("pi", QWEN_DENKT, 0)),
    );
    assert_eq!((e, mark), (Ok(true), true));
    let (e, _, _o) = fall(
        "w-pi-off",
        "pi",
        "lokal-beispiel",
        Some(liste_jetzt("pi", QWEN_OFF, 0)),
    );
    assert_eq!(e, Ok(false));
}

#[test]
fn step_4b_checks_the_effort_after_the_model() {
    let o = crate::testhilfe::Ordner::neu("w-effort");
    let w = o.0.clone();
    let text = format!(
        r#"{{"fassung":2,"sitzung":"s-4","fortsetzung_von":null,"harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"{}","effort":"low","name":null}}"#,
        w.join("arbeit").display()
    );
    // the limit allows low for pi, so stage 18 of contract 1 passes and step 4b decides
    let einst = EINST.replacen(
        r#""kundendaten_an_cloud""#,
        r#""effort":{"grenzen":[{"harness":"pi","erlaubt":["off","low"]}]},"kundendaten_an_cloud""#,
        1,
    );
    let (l, _) = als_worker(&w, &text, Some(&liste_jetzt("pi", QWEN_OFF, 0)), &einst);
    assert_eq!(l.map(|_| ()), Err(Fehler::EffortNichtWaehlbar));
    assert!(!markiert(&w));
    let (l, _) = als_worker(&w, &text, Some(&liste_jetzt("pi", QWEN_DENKT, 0)), &einst);
    assert_eq!(l.map(|l| l.denkt), Ok(true));
    // the model before the effort: a model that is not waehlbar with an effort that is not either
    let ohne = r#"{"modell":"qwen3:8b","verfuegbar":"nein","grund":"kein_chat","efforts":["off"]}"#;
    let anderes = r#"{"modell":"granite4:micro","verfuegbar":"ja","grund":null,"efforts":["off"]}"#;
    let o2 = crate::testhilfe::Ordner::neu("w-effort-2");
    let w2 = o2.0.clone();
    let text2 = text.replace(
        &w.join("arbeit").display().to_string(),
        &w2.join("arbeit").display().to_string(),
    );
    let (l, _) = als_worker(
        &w2,
        &text2,
        Some(&liste_jetzt("pi", &format!("{ohne},{anderes}"), 0)),
        &einst,
    );
    assert_eq!(l.map(|_| ()), Err(Fehler::ModellNichtWaehlbar));
}

#[test]
fn without_worker_step_4b_does_not_run() {
    let o = crate::testhilfe::Ordner::neu("ohne-worker");
    let w = &o.0;
    let konfig = welt(w);
    let start = w.join("start/start.json");
    schreiben(
        &start,
        &start_text(w, "copilot", "cloud-beispiel", None),
        0o600,
    );
    // no list anywhere: the start passes as before and nothing thinks
    let l = pruefen_mit(
        &[start.into_os_string()],
        || Some(konfig.clone()),
        || Ok(vorgabe_gleich()),
    )
    .expect("valid");
    assert!(!l.denkt);
    assert!(markiert(w));
}

#[test]
fn a_clock_that_cannot_be_read_is_nicht_geprueft() {
    let o = crate::testhilfe::Ordner::neu("w-uhr");
    let w = &o.0;
    let l = lage(w, "copilot", "cloud-beispiel", None);
    let route = l.route().expect("route");
    let liste = liste_jetzt("copilot", SONNET_JA, 0);
    let quelle = |_: &Startdatei, _: &Route, _: &Konfig, _: i64| Some(liste.clone());
    assert_eq!(
        modellwahl_pruefen(&l.start, &l.einst, route, &l.konfig, None, &quelle),
        Err(Fehler::ModellwahlNichtGeprueft)
    );
    assert_eq!(
        modellwahl_pruefen(&l.start, &l.einst, route, &l.konfig, jetzt_ms(), &quelle),
        Ok(true)
    );
}

#[test]
fn the_list_of_copilot_is_the_file_of_the_holder_below_the_own_home() {
    use std::os::unix::fs::PermissionsExt;
    let o = crate::testhilfe::Ordner::neu("w-datei");
    let w = &o.0;
    let l = lage(w, "copilot", "cloud-beispiel", None);
    let route = l.route().expect("route");
    let jetzt = jetzt_ms().expect("clock");
    assert_eq!(
        modellliste(&l.start, route, &l.konfig, jetzt),
        None,
        "no file"
    );
    let ziel = modellwahl::datei::route_ziele(route)[0];
    let datei = modellwahl::datei::copilot_pfad(&l.konfig.heim, ziel).expect("name");
    let ordner = datei.parent().expect("folder");
    std::fs::create_dir_all(ordner).expect("folder");
    std::fs::set_permissions(ordner, std::fs::Permissions::from_mode(0o700)).expect("mode");
    let inhalt = format!(
        r#"{{"fassung":1,"harness":"copilot","anbieter":"copilot","quelle":"halter-get-models","stand":"gemessen","grund":null,"gemessen_ms":{jetzt},"verworfen":0,"abgeschnitten":false,"modelle":[{SONNET_JA}]}}"#
    );
    schreiben(&datei, &inhalt, 0o600);
    let liste = modellliste(&l.start, route, &l.konfig, jetzt).expect("list");
    assert!(liste.eintrag("claude-sonnet-5.5").is_some());
    std::fs::set_permissions(ordner, std::fs::Permissions::from_mode(0o755)).expect("mode");
    assert_eq!(
        modellliste(&l.start, route, &l.konfig, jetzt),
        None,
        "folder 0755"
    );
}

/// A stand-in of a local server that wants the key `will` for `GET /v1/models` (401 without it) and has no tags. Each
/// head goes back before the answer, so all heads are there when the measurement returns.
fn server_mit_schluessel(will: &'static str) -> (u16, std::sync::mpsc::Receiver<String>) {
    use std::io::{Read, Write};
    let hoerer = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = hoerer.local_addr().expect("addr").port();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for strom in hoerer.incoming().take(8) {
            let Ok(mut s) = strom else { return };
            let mut kopf = Vec::new();
            let mut b = [0_u8; 1];
            while !kopf.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
                kopf.push(b[0]);
            }
            let kopf = String::from_utf8_lossy(&kopf).into_owned();
            let mit = kopf.contains(&format!("\r\nAuthorization: Bearer {will}\r\n"));
            let (status, koerper) = match (kopf.starts_with("GET /v1/models "), mit) {
                (true, true) => ("200 OK", r#"{"data":[{"id":"qwen3:8b"}]}"#),
                (true, false) => ("401 Unauthorized", "{}"),
                _ => ("404 Not Found", "{}"),
            };
            let _ = tx.send(kopf);
            let _ = write!(
                s,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{koerper}",
                koerper.len()
            );
        }
    });
    (port, rx)
}

/// Every file below `o` but `ausser`, as text.
fn alle_texte(o: &Path, ausser: &Path, aus: &mut Vec<(PathBuf, String)>) {
    for e in std::fs::read_dir(o).expect("folder").flatten() {
        let p = e.path();
        let art = e.file_type().expect("type");
        if art.is_dir() {
            alle_texte(&p, ausser, aus);
        } else if art.is_file() && p != ausser {
            let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap_or_default()).into_owned();
            aus.push((p, t));
        }
    }
}

#[test]
fn step_4b_measures_with_the_key_file_of_the_route_and_never_shows_the_key() {
    const MARKE: &str = "MARKE7q2x9w4";
    let o = crate::testhilfe::Ordner::neu("w-schluessel");
    let w = &o.0;
    let l = lage(w, "pi", "lokal-beispiel", None);
    // the key file of the route is the one step 7a gives the model path
    let datei = l
        .konfig
        .schluessel
        .get("lokal-beispiel")
        .expect("key file")
        .clone();
    schreiben(&datei, &format!("{MARKE}\n"), 0o600);
    let (port, rx) = server_mit_schluessel(MARKE);
    let einst = einstellungen::lesen(
        EINST
            .replace("127.0.0.1:11434", &format!("127.0.0.1:{port}"))
            .as_bytes(),
    )
    .expect("settings");
    let route = einst.route("lokal-beispiel").expect("route");
    let jetzt = jetzt_ms().expect("clock");
    let liste = modellliste(&l.start, route, &l.konfig, jetzt).expect("list");
    assert_eq!(liste.stand(), modellwahl::Stand::Gemessen, "{liste:?}");
    assert!(liste.eintrag("qwen3:8b").is_some());
    let koepfe: Vec<String> = rx.try_iter().collect();
    assert_eq!(koepfe.len(), 3, "{koepfe:?}");
    assert_eq!(koepfe.iter().filter(|k| k.contains(MARKE)).count(), 1);
    assert!(
        modellwahl_pruefen(
            &l.start,
            &einst,
            route,
            &l.konfig,
            Some(jetzt),
            &modellliste
        )
        .is_ok()
    );
    // a wrong key: not checked; the key is in no error, no list and no file but its own
    let (port, rx) = server_mit_schluessel("ANDERS3k8");
    let einst = einstellungen::lesen(
        EINST
            .replace("127.0.0.1:11434", &format!("127.0.0.1:{port}"))
            .as_bytes(),
    )
    .expect("settings");
    let route = einst.route("lokal-beispiel").expect("route");
    let liste = modellliste(&l.start, route, &l.konfig, jetzt).expect("list");
    assert_eq!(liste.stand(), modellwahl::Stand::NichtGeprueft);
    assert!(!format!("{liste:?}").contains(MARKE));
    let fehler = modellwahl_pruefen(
        &l.start,
        &einst,
        route,
        &l.konfig,
        Some(jetzt),
        &modellliste,
    )
    .expect_err("not checked");
    assert_eq!(fehler.code(), "lauf.modellwahl_nicht_geprueft");
    let texte = format!("{fehler:?} {} {}", fehler.code(), fehler.grund());
    assert!(!texte.contains(MARKE), "{texte}");
    // asked with the key once in each of the two measurements
    assert_eq!(rx.try_iter().filter(|k| k.contains(MARKE)).count(), 2);
    let mut dateien = Vec::new();
    alle_texte(w, &datei, &mut dateien);
    for (p, t) in &dateien {
        assert!(!t.contains(MARKE), "{}", p.display());
    }
    // without an entry for the route: no key, not checked
    let mut ohne = l.konfig.clone();
    ohne.schluessel.clear();
    let (port, rx) = server_mit_schluessel(MARKE);
    let einst = einstellungen::lesen(
        EINST
            .replace("127.0.0.1:11434", &format!("127.0.0.1:{port}"))
            .as_bytes(),
    )
    .expect("settings");
    let route = einst.route("lokal-beispiel").expect("route");
    assert_eq!(
        modellliste(&l.start, route, &ohne, jetzt).map(|l| l.stand()),
        Some(modellwahl::Stand::NichtGeprueft)
    );
    assert_eq!(rx.try_iter().count(), 1);
}

// ---- local route without a model (contract 1, "Lokale Route ohne Modell") -----------------------------------------

/// The settings of the tests with the local route without `modell` (contract 2, stage 18).
fn einst_route_without_a_model() -> String {
    let ohne = EINST.replacen(r#","modell":"qwen3:8b""#, "", 1);
    assert_ne!(ohne, EINST, "the local route carried a model");
    ohne
}

/// Settings of version 1: the local route has no target.
const EINST_F1: &str = r#"{"fassung":1,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern"},{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten"}],"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

/// A start of the world `w` with the model `modell` (`None`: without the key `modell`).
fn start_text_route_without_a_model(w: &Path, harness: &str, modell: Option<&str>) -> String {
    let basis = start_text(w, harness, "lokal-beispiel", None);
    let alt = if harness == "copilot" {
        "claude-sonnet-5.5"
    } else {
        "qwen3:8b"
    };
    match modell {
        Some(m) => basis.replacen(alt, m, 1),
        None => basis.replacen(&format!(r#""modell":"{alt}","#), "", 1),
    }
}

#[test]
fn step_4a_takes_the_model_of_the_start_at_a_local_route_without_a_model() {
    let ohne = einstellungen::lesen(einst_route_without_a_model().as_bytes()).expect("settings");
    let mit = vorgabe_gleich();
    let f1 = einstellungen::lesen(EINST_F1.as_bytes()).expect("settings of version 1");
    let r_ohne = ohne.route("lokal-beispiel").expect("route");
    let r_mit = mit.route("lokal-beispiel").expect("route");
    let r_f1 = f1.route("lokal-beispiel").expect("route");
    assert_eq!(r_ohne.modell(), None);
    let teile = |r: &Route, m: &str| lokal_teile(r, m).map(|(z, m)| (ziel_text(z), m.to_owned()));
    let ziel = "http://127.0.0.1:11434/v1".to_owned();
    // route without a model: the model of the start; without one 65 start.schluessel_fehlt
    assert_eq!(
        teile(r_ohne, "llama3.3:70b"),
        Ok((ziel.clone(), "llama3.3:70b".to_owned()))
    );
    let ohne_modell = Err(Fehler::Start(start::Fehler::SchluesselFehlt));
    assert_eq!(teile(r_ohne, ""), ohne_modell);
    assert_eq!(
        ziel_pruefen(Routenart::Lokal, r_ohne, "llama3.3:70b"),
        Ok(())
    );
    assert_eq!(
        ziel_pruefen(Routenart::Lokal, r_ohne, ""),
        Err(Fehler::Start(start::Fehler::SchluesselFehlt))
    );
    // route with a model: unchanged, the model of the route
    assert_eq!(
        teile(r_mit, "qwen3:8b"),
        Ok((ziel.clone(), "qwen3:8b".to_owned()))
    );
    assert_eq!(teile(r_mit, ""), Ok((ziel, "qwen3:8b".to_owned())));
    assert_eq!(ziel_pruefen(Routenart::Lokal, r_mit, "qwen3:8b"), Ok(()));
    // no target (settings of version 1): 78 lauf.ziel_fehlt, before the model
    for m in ["qwen3:8b", ""] {
        assert_eq!(
            ziel_pruefen(Routenart::Lokal, r_f1, m),
            Err(Fehler::ZielFehlt),
            "{m:?}"
        );
    }
    // a cloud route has no step 4a
    let cloud = ohne.route("cloud-beispiel").expect("route");
    assert_eq!(ziel_pruefen(Routenart::Cloud, cloud, ""), Ok(()));
    assert_eq!(ziel_pruefen(Routenart::Cloud, r_f1, ""), Ok(()));
}

#[test]
fn steps_1_to_5d_pass_a_start_with_a_model_on_a_local_route_without_a_model() {
    let einst = einst_route_without_a_model();
    let lauf = |name: &str, modell: Option<&str>| {
        let o = crate::testhilfe::Ordner::neu(name);
        let w = o.0.clone();
        let konfig = welt(&w);
        schreiben(&w.join("einst/e.json"), &einst, 0o600);
        let start = w.join("start/start.json");
        schreiben(
            &start,
            &start_text_route_without_a_model(&w, "pi", modell),
            0o600,
        );
        let l = pruefen_mit(
            &[start.into_os_string()],
            || Some(konfig.clone()),
            || Ok(einstellungen::lesen(einst.as_bytes()).expect("default")),
        );
        (l, markiert(&w), o)
    };
    let (l, mark, _o) = lauf("ohne-modell-gut", Some("llama3.3:70b"));
    let l = l.expect("start with a model");
    assert!(mark);
    assert_eq!(l.start.modell(), "llama3.3:70b");
    let r = l.einst.route("lokal-beispiel").expect("route");
    assert_eq!(r.modell(), None);
    assert_eq!(
        lokal_teile(r, l.start.modell()).map(|(_, m)| m),
        Ok("llama3.3:70b")
    );
    // without a model in the start: the same code as step 4a, before the folder mark and any file
    let (l, mark, o) = lauf("ohne-modell-leer", None);
    assert_eq!(
        l.map(|_| ()),
        Err(Fehler::Start(start::Fehler::SchluesselFehlt))
    );
    assert!(!mark);
    for name in SESSIONSDATEIEN {
        assert!(!o.0.join("start").join(name).exists(), "{name}");
    }
}

/// A checked start of the world `w` on the local route without a model, built without the checks of steps 2 to 5.
fn lage_route_without_a_model(w: &Path, harness: &str, modell: Option<&str>) -> Lage {
    let konfig = crate::konfig::lesen_datei(&welt(w)).expect("configuration");
    Lage {
        start: start::lesen_datei(start_text_route_without_a_model(w, harness, modell).as_bytes())
            .expect("start file"),
        einst: einstellungen::lesen(einst_route_without_a_model().as_bytes()).expect("settings"),
        konfig,
        startordner: w.join("start"),
        ordner: w.join("arbeit"),
        fortsetzung: None,
        denkt: false,
        gate_kanal: None,
        mcp_hub: None,
        mcp_shim: None,
        firma: None,
    }
}

/// Step 7a with a project in the start (contract 1, "Feld `projekt`"; contract 8, section 8a): the model path of the local route
/// gets `--projekt` after its own options; mode `kopf-einsetzen` gets no cost option, because it ends with `mw.aufruf` on one.
#[cfg(target_os = "linux")]
#[test]
fn step_7a_hands_the_project_of_the_start_only_to_the_local_model_path() {
    let mit_projekt = |w: &Path, route: &str| {
        let mut l = lage(w, "pi", route, None);
        let text = start_text(w, "pi", route, None).replacen('{', r#"{"projekt":"p-1","#, 1);
        l.start =
            start::lesen_datei_nach(text.as_bytes(), start::Pfadform::Posix).expect("start file");
        assert_eq!(l.start.projekt(), Some("p-1"));
        l
    };
    let basis = crate::testhilfe::Ordner::neu("modellweg-projekt");
    let w = &basis.0;
    let sock = w.join("m.sock");
    let l = mit_projekt(w, "lokal-beispiel");
    let mut spuren = Spuren::default();
    let (k, _) =
        modellweg_starten(&l, route(&l, "lokal-beispiel"), &sock, &mut spuren).expect("local");
    let args = std::fs::read_to_string(w.join("bin/modellweg.args")).expect("arguments");
    let mut erwartet = modellweg_basis(&l, "openai-lokal", &sock);
    erwartet.extend(strings(&[
        "--ziel",
        "http://127.0.0.1:11434/v1",
        "--modell",
        "qwen3:8b",
        "--schluessel-datei",
    ]));
    erwartet.push(w.join("k/lokal").display().to_string());
    erwartet.extend(strings(&["--projekt", "p-1"]));
    assert_eq!(args.lines().collect::<Vec<_>>(), erwartet);
    k.beenden();
    let basis2 = crate::testhilfe::Ordner::neu("modellweg-projekt-cloud");
    let l = mit_projekt(&basis2.0, "cloud-beispiel");
    let (k, _) =
        modellweg_starten(&l, route(&l, "cloud-beispiel"), &sock, &mut spuren).expect("cloud");
    let args = std::fs::read_to_string(basis2.0.join("bin/modellweg.args")).expect("arguments");
    assert!(args.lines().any(|z| z == "kopf-einsetzen"), "{args}");
    assert!(
        !args
            .lines()
            .any(|z| z == "--projekt" || z.starts_with("--kosten-")),
        "{args}"
    );
    k.beenden();
    spuren.loeschen();
}

/// Step 7a with a price of the level `firma` (contract 8, section 8a; `regelebenen::kosten::preis`): from the state of the
/// company default to the arguments of the model path. A hit on the route and the model of the session gives the four price
/// options before `--projekt`; a state without an entry for the model gives none of them.
#[cfg(target_os = "linux")]
#[test]
fn step_7a_hands_the_price_of_the_firm_from_the_state_to_the_local_model_path() {
    let stand = |modell: &str| {
        regelebenen::Stand::aus_wert(&serde_json::json!({
            "klassen": ["oeffentlich", "intern"], "admins": [], "gruppen": {},
            "werte": {"firma": {"kosten.preise": {"waehrung": "EUR", "einheit": 9, "routen": {
                "lokal-beispiel": [{"modell": modell, "preis_ein": 3000, "preis_aus": 15000}]}}},
                "gruppen": {}, "nutzer": {}}
        }))
        .expect("state")
    };
    let lauf = |name: &str, firma: regelebenen::Stand| {
        let basis = crate::testhilfe::Ordner::neu(name);
        let w = &basis.0;
        let sock = w.join("m.sock");
        let mut l = lage(w, "pi", "lokal-beispiel", None);
        let text =
            start_text(w, "pi", "lokal-beispiel", None).replacen('{', r#"{"projekt":"p-1","#, 1);
        l.start =
            start::lesen_datei_nach(text.as_bytes(), start::Pfadform::Posix).expect("start file");
        l.firma = Some(firma);
        let mut spuren = Spuren::default();
        let (k, cloud) =
            modellweg_starten(&l, route(&l, "lokal-beispiel"), &sock, &mut spuren).expect("local");
        assert!(cloud.is_none());
        let args = std::fs::read_to_string(w.join("bin/modellweg.args")).expect("arguments");
        let mut erwartet = modellweg_basis(&l, "openai-lokal", &sock);
        erwartet.extend(strings(&[
            "--ziel",
            "http://127.0.0.1:11434/v1",
            "--modell",
            "qwen3:8b",
            "--schluessel-datei",
        ]));
        erwartet.push(w.join("k/lokal").display().to_string());
        k.beenden();
        spuren.loeschen();
        (args, erwartet)
    };
    let (args, mut erwartet) = lauf("modellweg-preis", stand("qwen3:8b"));
    erwartet.extend(strings(&[
        "--kosten-preis-ein",
        "3000",
        "--kosten-preis-aus",
        "15000",
        "--kosten-waehrung",
        "EUR",
        "--kosten-einheit",
        "9",
        "--projekt",
        "p-1",
    ]));
    assert_eq!(args.lines().collect::<Vec<_>>(), erwartet);
    // the entry names another model: no price, the project alone
    let (args, mut erwartet) = lauf("modellweg-preis-anders", stand("qwen3:14b"));
    erwartet.extend(strings(&["--projekt", "p-1"]));
    assert_eq!(args.lines().collect::<Vec<_>>(), erwartet);
}

/// Step 7a without a model: no model path at all (fail closed). Only `copilot` may leave the model out; step 4 never lets
/// it reach a local route, so the call is the second line.
#[test]
fn step_7a_starts_no_model_path_at_a_route_without_a_model_and_a_start_without_one() {
    let basis = crate::testhilfe::Ordner::neu("modellweg-ohne-modell");
    let w = &basis.0;
    let l = lage_route_without_a_model(w, "copilot", None);
    assert_eq!(l.start.modell(), "");
    let r = l.einst.route("lokal-beispiel").expect("route");
    let mut spuren = Spuren::default();
    assert_eq!(
        modellweg_starten(&l, r, &w.join("m.sock"), &mut spuren).map(|_| ()),
        Err(Fehler::Start(start::Fehler::SchluesselFehlt))
    );
    assert!(!w.join("bin/modellweg.args").exists(), "no child");
}

/// Step 7a at a local route without a model: the model path gets the model of the start.
#[cfg(target_os = "linux")]
#[test]
fn step_7a_passes_the_model_of_the_start_at_a_route_without_a_model() {
    let basis = crate::testhilfe::Ordner::neu("modellweg-route-ohne-modell");
    let w = &basis.0;
    let sock = w.join("m.sock");
    let l = lage_route_without_a_model(w, "pi", Some("llama3.3:70b"));
    let mut spuren = Spuren::default();
    let (k, cloud) =
        modellweg_starten(&l, route(&l, "lokal-beispiel"), &sock, &mut spuren).expect("local");
    assert!(cloud.is_none());
    let args = std::fs::read_to_string(w.join("bin/modellweg.args")).expect("arguments");
    let mut erwartet = modellweg_basis(&l, "openai-lokal", &sock);
    erwartet.extend(strings(&[
        "--ziel",
        "http://127.0.0.1:11434/v1",
        "--modell",
        "llama3.3:70b",
        "--schluessel-datei",
    ]));
    erwartet.push(w.join("k/lokal").display().to_string());
    assert_eq!(args.lines().collect::<Vec<_>>(), erwartet);
    k.beenden();
    spuren.loeschen();
}

/// Step 4b of a worker at a local route without a model: the model of the start is checked against the list of the
/// target; one outside the list never starts.
#[test]
fn step_4b_checks_the_model_of_the_start_at_a_route_without_a_model() {
    let einst = einst_route_without_a_model();
    let fall = |name: &str, modell: &str| {
        let o = crate::testhilfe::Ordner::neu(name);
        let w = o.0.clone();
        let konfig = welt(&w);
        schreiben(&w.join("einst/e.json"), &einst, 0o600);
        let start = w.join("start/start.json");
        schreiben(
            &start,
            &start_text_route_without_a_model(&w, "pi", Some(modell)),
            0o600,
        );
        let liste = liste_jetzt("pi", QWEN_OFF, 0);
        let quelle = |_: &Startdatei, _: &Route, _: &Konfig, _: i64| Some(liste.clone());
        let l = pruefen_mit_wahl(
            &[start.into_os_string()],
            || Some(konfig.clone()),
            || Ok(einstellungen::lesen(einst.as_bytes()).expect("default")),
            KEINE_FIRMA,
            Some(&quelle),
        );
        (l.map(|_| ()), markiert(&w))
    };
    assert_eq!(fall("w-ohne-modell-gut", "qwen3:8b"), (Ok(()), true));
    assert_eq!(
        fall("w-ohne-modell-fremd", "llama3.3:70b"),
        (Err(Fehler::ModellNichtWaehlbar), false)
    );
}

#[test]
fn the_end_of_the_pre_run_of_pi_names_the_fault_of_the_start() {
    let w = "0123456789abcdef0123456789abcdef";
    let ende = |rc: Option<i32>, fehler: &[u8]| vorlauf_ende(Some((rc, fehler.to_vec())), w);
    assert_eq!(
        ende(Some(0), format!("wb-gate: geladen {w}\n").as_bytes()),
        Ok(())
    );
    assert_eq!(ende(Some(0), b""), Err(Fehler::HarnessFehlt), "no mark");
    assert_eq!(
        ende(Some(0), b"wb-gate: geladen\n"),
        Err(Fehler::HarnessFehlt),
        "the mark without the value"
    );
    assert_eq!(
        ende(
            Some(0),
            format!("wb-gate: geladen {w}\nwb-gate: geladen {w}\n").as_bytes()
        ),
        Err(Fehler::HarnessFehlt),
        "the mark twice"
    );
    assert_eq!(
        ende(
            Some(69),
            b"lauf.einschluss_fehlt: Einschluss nicht verfuegbar\nlauf.einschluss_teil: 4 wirt\n"
        ),
        Err(Fehler::EinschlussFehlt),
        "the starter refused"
    );
    assert_eq!(
        ende(
            Some(1),
            b"x lauf.einschluss_fehlt: Einschluss nicht verfuegbar\n"
        ),
        Err(Fehler::HarnessFehlt),
        "the line of the starter only at the start"
    );
    assert_eq!(
        vorlauf_ende(None, "0123456789abcdef0123456789abcdef"),
        Err(Fehler::HarnessFehlt),
        "no end"
    );
}

/// Step 6g reaches the start: with the key `ausfuhrtor` and without the field `git` a working folder in a repository ends it, the
/// same folder outside a repository has no git part; without the key nothing is looked at.
#[test]
fn the_step_of_the_git_folder_refuses_a_working_folder_in_a_repository() {
    use crate::fehler::PersonGrund;
    let o = crate::testhilfe::Ordner::neu("git-schritt");
    let w = std::fs::canonicalize(&o.0).expect("canonical");
    let mut l = lage(&w, "pi", "lokal-beispiel", None);
    let umgebung = Umgebung {
        namen: Vec::new(),
        term: None,
        xdg_cache: None,
    };
    let hooks = w.join("hooks");
    std::fs::create_dir(&hooks).expect("folder");
    let schritt = |l: &Lage| git_einrichten(l, &umgebung).map(|e| e.is_some());
    std::fs::create_dir_all(w.join("arbeit/.git")).expect("folder");
    assert_eq!(schritt(&l), Ok(false));
    l.konfig.ausfuhrtor = Some(crate::konfig_form::Ausfuhrtor {
        hookordner: hooks.display().to_string(),
        konto: Some(rustix::process::getuid().as_raw().wrapping_add(1)),
    });
    assert_eq!(
        schritt(&l),
        Err(Fehler::GitPerson {
            grund: PersonGrund::Angaben,
            repo: l.ordner.clone(),
            hookordner: hooks,
        })
    );
    std::fs::remove_dir(w.join("arbeit/.git")).expect("remove");
    assert_eq!(schritt(&l), Ok(false));
}

/// Contract `dienst`, Nachtrag 18.12.2026 "MCP-Hub je Sitzung", point 3.8: step 1 takes `--mcp-hub <pfad>` only right before the start
/// file, after every other option, only with `--meldung`; the call of Windows has no hub.
#[test]
fn step_1_takes_the_socket_of_the_hub_only_right_before_the_start_file() {
    use crate::aufruf::Aufruf;
    let os = |w: &[&str]| -> Vec<OsString> { w.iter().map(OsString::from).collect() };
    let (m, g, h, s) = (
        "/srv/beispiel/m.sock",
        "/srv/beispiel/gate.sock",
        "/run/user/1000/werkbank/hub/s-1/mcp.sock",
        "/srv/beispiel/start.json",
    );
    for (args, worker, gate) in [
        (os(&["--meldung", m, "--mcp-hub", h, s]), false, None),
        (
            os(&["--meldung", m, "--worker", "--mcp-hub", h, s]),
            true,
            None,
        ),
        (
            os(&["--meldung", m, "--gate-kanal", g, "--mcp-hub", h, s]),
            false,
            Some(Path::new(g)),
        ),
        (
            os(&[
                "--meldung",
                m,
                "--worker",
                "--gate-kanal",
                g,
                "--mcp-hub",
                h,
                s,
            ]),
            true,
            Some(Path::new(g)),
        ),
    ] {
        assert_eq!(
            aufruf_mit_kanal_lesen(&args),
            Ok(Aufruf {
                meldung: Some(Path::new(m)),
                worker,
                gate_kanal: gate,
                mcp_hub: Some(Path::new(h)),
                startdatei: args.last().expect("start file"),
            }),
            "{args:?}"
        );
        assert_eq!(
            aufruf_lesen(&args),
            Err(Fehler::Aufruf),
            "Windows: {args:?}"
        );
    }
    for falsch in [
        os(&["--mcp-hub", h, s]),
        os(&["--meldung", m, "--mcp-hub", "mcp.sock", s]),
        os(&["--meldung", m, "--mcp-hub", "/a/../mcp.sock", s]),
        os(&["--meldung", m, "--mcp-hub", h, "--mcp-hub", h, s]),
        os(&["--meldung", m, "--mcp-hub", h, "--gate-kanal", g, s]),
        os(&["--meldung", m, "--mcp-hub", h]),
        os(&["--meldung", m, "--mcp-hub", h, s, "x"]),
        os(&["--meldung", m, "--mcp-hub", h, "--mcp-hub"]),
    ] {
        assert_eq!(
            aufruf_mit_kanal_lesen(&falsch),
            Err(Fehler::Aufruf),
            "{falsch:?}"
        );
    }
}

/// Contract `dienst`, Nachtrag "MCP-Hub je Sitzung", point 6: with the shim every MCP file and every set of managed settings holds
/// exactly one more server, `werkbank`, with the shim without arguments; without the shim the text stays byte for byte.
#[test]
fn the_hub_is_one_more_mcp_entry_werkbank_at_every_harness() {
    let such = Path::new("/usr/lib/werkbank/such-mcp");
    let shim = Path::new("/usr/lib/werkbank/werkbank-mcp-shim");
    let gate = Path::new("/usr/lib/werkbank/gate");
    let texte = [
        ("claude", harness::claude_mcp(such)),
        ("claude", harness::claude_verwaltet(such, gate)),
        ("copilot", harness::copilot_mcp(such)),
        ("copilot", harness::copilot_verwaltet(such)),
        ("pi", harness::pi_mcp(such)),
        (
            "opencode",
            harness::opencode_konfig("qwen3:8b", None, Some(such)),
        ),
    ];
    for (name, text) in &texte {
        assert_eq!(
            harness::mit_werkbank(name, text, None).as_deref(),
            Some(text.as_str())
        );
        let mit = harness::mit_werkbank(name, text, Some(shim)).expect("one place");
        let v: serde_json::Value = serde_json::from_str(&mit).expect("json");
        let alt: serde_json::Value = serde_json::from_str(text).expect("json");
        if let Some(erlaubt) = v.get("allowedMcpServers") {
            assert_eq!(
                erlaubt,
                &serde_json::json!([{"serverCommand": [shim]}, {"serverCommand": [such]}]),
                "{name}"
            );
        } else {
            let (server, alt_server) = match *name {
                "opencode" => (&v["mcp"], &alt["mcp"]),
                _ => (&v["mcpServers"], &alt["mcpServers"]),
            };
            let o = server.as_object().expect("servers");
            assert_eq!(
                o.len(),
                alt_server.as_object().expect("servers").len() + 1,
                "{name}"
            );
            let w = &server["werkbank"];
            let befehl = if *name == "opencode" {
                w["command"].clone()
            } else {
                assert_eq!(w["args"], serde_json::json!([]), "{name}");
                serde_json::json!([w["command"]])
            };
            assert_eq!(befehl, serde_json::json!([shim]), "{name}");
            assert_eq!(server["such-mcp"], alt_server["such-mcp"], "{name}");
        }
    }
    // a text without exactly one place, and an unknown harness, give no file (fail closed)
    assert_eq!(harness::mit_werkbank("claude", "{}", Some(shim)), None);
    assert_eq!(
        harness::mit_werkbank("fremd", &harness::claude_mcp(such), Some(shim)),
        None
    );
}

/// Step 7a at a company path that cannot be taken (contract 8, part E, section E7, E-2): the diagnosis `fw.*` ends the start
/// before the model path, never a fallback; a route that is no company path starts as before (the other tests of step 7a).
#[test]
fn step_7a_ends_a_company_path_that_cannot_be_taken_before_the_model_path() {
    let basis = crate::testhilfe::Ordner::neu("modellweg-firmenweg");
    let w = &basis.0;
    let firma = br#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
 "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}, "routen": [
 {"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern", "netzziele": [
  {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
   "pfade": [{"methode": "POST", "pfad": "/chat/completions"}]}]},
 {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten",
  "ziel": "https://gateway.firma.example:8443/v1", "modell": "lokal-beispiel/modell-a", "netzziele": []}]}"#;
    let mut l = lage(w, "pi", "lokal-beispiel", None);
    l.einst = einstellungen::lesen(firma).expect("a valid file of contract 2");
    l.konfig.schluessel.remove("lokal-beispiel");
    l.konfig.ca_zulassung = "offen".to_owned();
    let mut spuren = Spuren::default();
    let r = l.einst.route("lokal-beispiel").expect("route").clone();
    let f = modellweg_starten(&l, &r, &w.join("m.sock"), &mut spuren)
        .map(|_| ())
        .expect_err("no model path");
    assert_eq!(
        f,
        Fehler::Firmenweg(crate::firmenweg::Diagnose::SchluesselFehlt)
    );
    assert_eq!(
        f.zeile(),
        "lauf.modellweg_fehlt: Modellweg nicht startbar\nlauf.firmenweg: fw.schluessel_fehlt: Kein Schluessel fuer das Gateway beim Halter\n"
    );
    assert_eq!(f.exitcode(), 69);
    let r = l.einst.route("cloud-beispiel").expect("route").clone();
    let f = modellweg_starten(&l, &r, &w.join("m.sock"), &mut spuren)
        .map(|_| ())
        .expect_err("no model path");
    assert_eq!(f, Fehler::Firmenweg(crate::firmenweg::Diagnose::CaOffen));
    assert_eq!(
        f.zeile(),
        "lauf.ca_nicht_zugelassen: Lokale CA nicht zugelassen\nlauf.firmenweg: fw.ca_offen: Lokale CA nicht zugelassen, Admin fragen\n"
    );
    assert_eq!(f.exitcode(), 78);
    assert!(!w.join("bin/modellweg.args").exists(), "no child");
    spuren.loeschen();
}

/// Step 7a at the gateway of the company (contract 8, section 5.2, addendum of 18.12.2026): the key lies with the holder,
/// so the model path gets `--halter-ziel <host>` and never `--schluessel-datei`, also without an entry in `schluessel`.
/// Counter-checks: a link named `anmeldung.gateway` is no sign-in (`fw.schluessel_fehlt`), and the loopback route keeps
/// its key file (the test of each kind of route).
#[test]
fn step_7a_hands_the_gateway_to_the_holder() {
    let basis = crate::testhilfe::Ordner::neu("modellweg-gateway");
    let w = &basis.0;
    let firma = br#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
 "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}, "routen": [
 {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten",
  "ziel": "https://gateway.firma.example:8443/v1", "modell": "lokal-beispiel/modell-a", "netzziele": []}]}"#;
    let mut l = lage(w, "pi", "lokal-beispiel", None);
    l.einst = einstellungen::lesen(firma).expect("a valid file of contract 2");
    l.konfig.schluessel.remove("lokal-beispiel");
    let geheim = w.join("heim/.local/state/agent-workbench/halter/geheim");
    std::fs::create_dir_all(&geheim).expect("store");
    std::os::unix::fs::symlink(w.join("k/lokal"), geheim.join("anmeldung.gateway")).expect("link");
    let sock = w.join("m.sock");
    let mut spuren = Spuren::default();
    let r = l.einst.route("lokal-beispiel").expect("route").clone();
    let fehler = modellweg_starten(&l, &r, &sock, &mut spuren)
        .map(|_| ())
        .expect_err("a link is no sign-in");
    assert_eq!(
        fehler,
        Fehler::Firmenweg(crate::firmenweg::Diagnose::SchluesselFehlt)
    );
    assert!(!w.join("bin/modellweg.args").exists(), "no child");
    std::fs::remove_file(geheim.join("anmeldung.gateway")).expect("remove the link");
    std::fs::write(geheim.join("anmeldung.gateway"), b"wert\n").expect("sign-in");
    let (kind, cloud) = modellweg_starten(&l, &r, &sock, &mut spuren).expect("gateway");
    assert!(cloud.is_none());
    let args = std::fs::read_to_string(w.join("bin/modellweg.args")).expect("arguments");
    let mut erwartet = modellweg_basis(&l, "openai-lokal", &sock);
    erwartet.extend(strings(&[
        "--ziel",
        "https://gateway.firma.example:8443/v1",
        "--modell",
        "lokal-beispiel/modell-a",
        "--halter-ziel",
        "gateway.firma.example",
    ]));
    let zeilen: Vec<&str> = args.lines().collect();
    assert_eq!(&zeilen[..erwartet.len()], erwartet.as_slice());
    assert!(!zeilen.contains(&"--schluessel-datei"), "{args}");
    kind.beenden();
    spuren.loeschen();
}

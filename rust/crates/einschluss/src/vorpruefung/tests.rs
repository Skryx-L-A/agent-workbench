//! Tests of the checks before the start that need no Linux kernel: the pure rules, and the folder, `bwrap` and test-run
//! checks with scripts in place of `bwrap`. The checks of a real `bwrap` and of the sockets have their cases in
//! `tests/vorpruefung.rs` and `tests/aussen.rs`.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::beschreibung::{Beschreibung, System, Umgebung, Zustand};

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// A throw-away folder with a real path (the temporary folder may be a link on a Mac). Removed when dropped.
struct Ordner(PathBuf);

impl Ordner {
    fn neu() -> Ordner {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let basis = fs::canonicalize(std::env::temp_dir()).expect("temporary folder");
        let pfad = basis.join(format!("ei-vp-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&pfad);
        fs::create_dir_all(&pfad).expect("folder");
        Ordner(pfad)
    }

    fn skript(&self, name: &str, text: &str) -> PathBuf {
        let pfad = self.0.join(name);
        skript_in_kindprozess_schreiben(&pfad, text);
        pfad
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn uid_von(pfad: &Path) -> u32 {
    fs::metadata(pfad).expect("meta").uid()
}

/// Writes an executable script from a child process. A write descriptor opened in this process can leak into the fork
/// of another test thread; `exec` of the script then fails with ETXTBSY ("text file busy") until that fork has
/// executed. In the child process the only write descriptor lives and ends there, before this function returns.
fn skript_in_kindprozess_schreiben(pfad: &Path, text: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut kind = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(pfad)
        .stdin(Stdio::piped())
        .spawn()
        .expect("writer");
    kind.stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("script text");
    assert!(kind.wait().expect("writer end").success(), "writer failed");
}

fn profil_in(o: &Ordner) -> Profil {
    let heim = o.0.join("heim");
    let b = Beschreibung {
        harness: "attrappe".to_owned(),
        arbeitsordner: o.0.join("arbeit"),
        programmordner: vec![o.0.join("programm")],
        zustand: Zustand {
            host: o.0.join("zustand"),
            name: ".zustand".to_owned(),
            fortsetzen: false,
            gespraech: None,
        },
        heim: heim.clone(),
        such_socket: o.0.join("such").join("such.sock"),
        modell_socket: None,
        anfordern_socket: None,
        gate_socket: None,
        lokal_weiter: None,
        dateien: Vec::new(),
        daten: Vec::new(),
        cloud: None,
        paket: None,
        umgebung: Umgebung {
            home: heim.to_string_lossy().into_owned(),
            path: "/usr/bin".to_owned(),
            term: "xterm".to_owned(),
            lang: "C".to_owned(),
            tmpdir: "/tmp".to_owned(),
        },
        geschuetzt: Vec::new(),
        argv: vec!["/usr/bin/true".to_owned()],
        marke_vorlader: None,
        git: None,
        system: System::usr_merge(uid_von(&o.0)),
    };
    Profil::bauen(&b).expect("profile builds")
}

#[test]
fn the_kernel_release_is_compared_by_number() {
    assert!(kernel_ab("6.2.0", 6, 2));
    assert!(kernel_ab("7.2.5-3-omarchy\n", 6, 2));
    assert!(kernel_ab("6.11.0-generic", 6, 2));
    assert!(kernel_ab("10.0", 6, 2));
    assert!(!kernel_ab("6.1.99", 6, 2));
    assert!(!kernel_ab("5.15.0-100-generic", 6, 2));
    assert!(!kernel_ab("", 6, 2));
    assert!(!kernel_ab("7", 6, 2));
    assert!(!kernel_ab("abc", 6, 2));
    assert!(kernel_ab("6.2", 6, 2));
}

#[test]
fn only_a_zero_or_a_new_kernel_without_the_file_closes_the_terminal() {
    assert!(tiocsti_geschlossen(Some("0"), "5.4.0"));
    assert!(tiocsti_geschlossen(Some("0\n"), "5.4.0"));
    assert!(!tiocsti_geschlossen(Some("1"), "7.2.5"));
    assert!(!tiocsti_geschlossen(Some("1\n"), "7.2.5"));
    assert!(!tiocsti_geschlossen(Some(""), "7.2.5"));
    assert!(!tiocsti_geschlossen(Some("00"), "7.2.5"));
    assert!(tiocsti_geschlossen(None, "6.2.0"));
    assert!(tiocsti_geschlossen(None, "7.2.5-3-omarchy"));
    assert!(!tiocsti_geschlossen(None, "6.1.0"));
    assert!(!tiocsti_geschlossen(None, ""));
}

#[test]
fn the_message_of_bwrap_is_short_and_plain() {
    assert_eq!(kurz(b"bwrap: error\n"), "bwrap: error?");
    assert_eq!(kurz(&[0xff, b'a']), "?a");
    let lang = vec![b'x'; 1000];
    assert_eq!(kurz(&lang).len(), MELDUNG_MAX);
    assert_eq!(kurz(b""), "");
}

#[test]
fn a_source_must_be_a_real_path_that_exists() {
    let o = Ordner::neu();
    assert!(quelle_pruefen(&o.0).is_ok());
    assert_eq!(
        quelle_pruefen(&o.0.join("fehlt")).expect_err("missing"),
        Fehler::QuelleUnbrauchbar("mount source missing")
    );
    let verweis = o.0.join("verweis");
    std::os::unix::fs::symlink(&o.0, &verweis).expect("link");
    assert_eq!(
        quelle_pruefen(&verweis).expect_err("link"),
        Fehler::QuelleUnbrauchbar("mount source is not a real path (link)")
    );
}

#[test]
fn an_own_folder_is_a_real_folder_of_this_user() {
    let o = Ordner::neu();
    let uid = uid_von(&o.0);
    let was = "x";
    assert_eq!(eigener_ordner(&o.0, uid, was), Ok(()));
    assert_eq!(
        eigener_ordner(&o.0, uid + 1, was),
        Err(Fehler::QuelleUnbrauchbar(was))
    );
    let datei = o.0.join("datei");
    fs::write(&datei, "x").expect("file");
    assert_eq!(
        eigener_ordner(&datei, uid, was),
        Err(Fehler::QuelleUnbrauchbar(was))
    );
    assert_eq!(
        eigener_ordner(&o.0.join("fehlt"), uid, was),
        Err(Fehler::QuelleUnbrauchbar("mount source missing"))
    );
}

#[test]
fn a_folder_is_empty_when_it_has_no_entry() {
    let o = Ordner::neu();
    assert!(ordner_leer(&o.0));
    fs::write(o.0.join("x"), "x").expect("file");
    assert!(!ordner_leer(&o.0));
    assert!(!ordner_leer(&o.0.join("fehlt")));
}

#[test]
fn bwrap_must_exist_and_be_an_executable_file() {
    let o = Ordner::neu();
    let profil = profil_in(&o);
    let mit = |pfad: PathBuf| profil.clone().mit_bwrap(pfad).bwrap_pruefen();
    assert_eq!(mit(o.0.join("fehlt")), Err(Fehler::BwrapFehlt));
    assert_eq!(mit(o.0.clone()), Err(Fehler::BwrapNichtAusfuehrbar));
    let nicht = o.0.join("nicht");
    fs::write(&nicht, "#!/bin/sh\n").expect("file");
    fs::set_permissions(&nicht, fs::Permissions::from_mode(0o644)).expect("mode");
    assert_eq!(mit(nicht), Err(Fehler::BwrapNichtAusfuehrbar));
    assert_eq!(mit(o.skript("gut", "#!/bin/sh\n")), Ok(()));
}

#[test]
fn the_test_run_reports_a_failure_with_status_and_message() {
    let o = Ordner::neu();
    let profil = profil_in(&o);
    let kaputt = o.skript("kaputt", "#!/bin/sh\necho boom >&2\nexit 3\n");
    assert_eq!(
        profil.clone().mit_bwrap(kaputt).probelauf(),
        Err(Fehler::Probelauf {
            status: Some(3),
            meldung: "boom?".to_owned()
        })
    );
    let gut = o.skript("gut", "#!/bin/sh\nexit 0\n");
    assert_eq!(profil.clone().mit_bwrap(gut).probelauf(), Ok(()));
    assert_eq!(
        profil.mit_bwrap(o.0.join("fehlt")).probelauf(),
        Err(Fehler::BwrapNichtAusfuehrbar)
    );
}

#[test]
fn the_test_run_ends_a_bwrap_that_does_not_answer_in_time() {
    let o = Ordner::neu();
    let langsam = o.skript("langsam", "#!/bin/sh\nexec sleep 20\n");
    let profil = profil_in(&o).mit_bwrap(langsam);
    let start = Instant::now();
    let ergebnis = profil.probelauf_frist(Duration::from_millis(300));
    let dauer = start.elapsed();
    assert_eq!(
        ergebnis,
        Err(Fehler::Probelauf {
            status: None,
            meldung: "no answer within the time limit".to_owned()
        })
    );
    assert!(dauer >= Duration::from_millis(300), "{dauer:?}");
    assert!(dauer < Duration::from_secs(5), "{dauer:?}");
}

#[test]
fn the_test_run_gets_true_as_its_program_and_an_empty_environment() {
    let o = Ordner::neu();
    let spur = o.0.join("spur");
    let text = format!(
        "#!/bin/sh\necho \"$@\" > {}\nenv > {}.env\nexit 0\n",
        spur.display(),
        spur.display()
    );
    let profil = profil_in(&o).mit_bwrap(o.skript("spur.sh", &text));
    let ergebnis = profil.probelauf();
    assert_eq!(ergebnis, Ok(()));
    let aufruf = fs::read_to_string(&spur).expect("args");
    assert!(aufruf.trim_end().ends_with("-- /usr/bin/true"), "{aufruf}");
    assert!(aufruf.contains("--unshare-net"), "{aufruf}");
    let umgebung = fs::read_to_string(format!("{}.env", spur.display())).expect("env");
    assert!(
        !umgebung.contains("HOME=") && !umgebung.contains("USER="),
        "{umgebung}"
    );
}

#[test]
fn a_missing_working_folder_is_named_before_the_platform() {
    let o = Ordner::neu();
    let profil = profil_in(&o);
    assert_eq!(profil.vorpruefen(), Err(Fehler::ArbeitsordnerFehlt));
}

#[test]
fn the_refusal_of_user_namespaces_is_recognised_by_the_message_of_bwrap() {
    for meldung in [
        "bwrap: loopback: Failed RTM_NEWADDR: Operation not permitted",
        "bwrap: No permissions to creating new namespace, likely because the kernel does not allow non-privileged user namespaces.",
        "bwrap: setting up uid map: Permission denied",
        "bwrap: kernel.unprivileged_userns_clone is 0",
    ] {
        assert!(namensraum_gesperrt(meldung), "{meldung}");
    }
    for meldung in ["bwrap: execvp x: No such file or directory", "boom", ""] {
        assert!(!namensraum_gesperrt(meldung), "{meldung}");
    }
}

#[test]
fn a_test_run_that_names_the_namespace_is_reported_as_the_namespace_refusal() {
    let o = Ordner::neu();
    let profil = profil_in(&o);
    let ubuntu = o.skript(
        "ubuntu",
        "#!/bin/sh\necho 'bwrap: loopback: Failed RTM_NEWADDR: Operation not permitted' >&2\nexit 1\n",
    );
    assert_eq!(
        profil.mit_bwrap(ubuntu).probelauf(),
        Err(Fehler::NamensraumGesperrt)
    );
}

// ---------------------------------------------------------------------------------------------------------------
// the sources of the cloud exit

use crate::beschreibung::{Cloud, Verteilung};
use std::os::unix::net::UnixListener;

/// A profile with a cloud exit whose sources exist: the folders, two sockets, the forwarder file and the bundle file
/// with the given modes. The listeners stay alive in the returned value.
fn cloud_profil(
    o: &Ordner,
    programm_modus: u32,
    bundle_modus: u32,
    programm_ist_ordner: bool,
) -> (Profil, Vec<UnixListener>) {
    for name in ["arbeit", "programm", "zustand", "such", "relay"] {
        fs::create_dir_all(o.0.join(name)).expect("folder");
    }
    let such = UnixListener::bind(o.0.join("such").join("such.sock")).expect("socket");
    let relay = UnixListener::bind(o.0.join("relay").join("relay.sock")).expect("socket");
    let programm = o.0.join("weiter");
    if programm_ist_ordner {
        fs::create_dir_all(&programm).expect("folder");
    } else {
        fs::write(&programm, "x").expect("file");
    }
    fs::set_permissions(&programm, fs::Permissions::from_mode(programm_modus)).expect("mode");
    let bundle = o.0.join("bundle.pem");
    fs::write(&bundle, "x").expect("file");
    fs::set_permissions(&bundle, fs::Permissions::from_mode(bundle_modus)).expect("mode");
    let heim = o.0.join("heim");
    let b = Beschreibung {
        harness: "copilot".to_owned(),
        arbeitsordner: o.0.join("arbeit"),
        programmordner: vec![o.0.join("programm")],
        zustand: Zustand {
            host: o.0.join("zustand"),
            name: ".copilot".to_owned(),
            fortsetzen: false,
            gespraech: None,
        },
        heim: heim.clone(),
        such_socket: o.0.join("such").join("such.sock"),
        modell_socket: None,
        anfordern_socket: None,
        gate_socket: None,
        lokal_weiter: None,
        dateien: Vec::new(),
        daten: Vec::new(),
        cloud: Some(Cloud {
            weiterreicher: o.0.join("relay").join("relay.sock"),
            weiter_programm: programm,
            bundle,
            verteilung: Verteilung::Ubuntu,
        }),
        paket: None,
        umgebung: Umgebung {
            home: heim.to_string_lossy().into_owned(),
            path: "/usr/bin".to_owned(),
            term: "xterm".to_owned(),
            lang: "C".to_owned(),
            tmpdir: "/tmp".to_owned(),
        },
        geschuetzt: Vec::new(),
        argv: vec!["/usr/bin/true".to_owned()],
        marke_vorlader: None,
        git: None,
        system: System::usr_merge(uid_von(&o.0)),
    };
    (
        Profil::bauen(&b).expect("profile builds"),
        vec![such, relay],
    )
}

#[test]
fn the_sources_of_the_cloud_exit_must_be_an_executable_file_and_a_readable_file() {
    let fehler = |was: &'static str| Err(Fehler::QuelleUnbrauchbar(was));
    let programm = "forwarder program is not an executable file";
    let bundle = "bundle is not a readable file";
    // the usual modes pass
    let o = Ordner::neu();
    let (profil, _l) = cloud_profil(&o, 0o755, 0o644, false);
    assert_eq!(profil.quellen_pruefen(), Ok(()));
    // the least that counts: execute only, read only (a mutant of the mask turns these red)
    let o = Ordner::neu();
    let (profil, _l) = cloud_profil(&o, 0o111, 0o444, false);
    assert_eq!(profil.quellen_pruefen(), Ok(()));
    // a program without an execute bit, a bundle without a read bit
    let o = Ordner::neu();
    let (profil, _l) = cloud_profil(&o, 0o644, 0o644, false);
    assert_eq!(profil.quellen_pruefen(), fehler(programm));
    let o = Ordner::neu();
    let (profil, _l) = cloud_profil(&o, 0o755, 0o200, false);
    assert_eq!(profil.quellen_pruefen(), fehler(bundle));
    // a folder in place of the program
    let o = Ordner::neu();
    let (profil, _l) = cloud_profil(&o, 0o755, 0o644, true);
    assert_eq!(profil.quellen_pruefen(), fehler(programm));
}

/// A profile of the local route whose sources exist: the model socket, the forwarder with `weiter_modus` and one
/// configuration file with `datei_modus`; `verweis` puts a link in place of the file.
fn lokal_profil(
    o: &Ordner,
    weiter_modus: u32,
    datei_modus: u32,
    verweis: bool,
) -> (Profil, Vec<UnixListener>) {
    for name in ["arbeit", "programm", "zustand", "such", "dateien"] {
        fs::create_dir_all(o.0.join(name)).expect("folder");
    }
    let such = UnixListener::bind(o.0.join("such").join("such.sock")).expect("socket");
    let modell = UnixListener::bind(o.0.join("such").join("modell.sock")).expect("socket");
    let weiter = o.0.join("weiter");
    fs::write(&weiter, "x").expect("file");
    fs::set_permissions(&weiter, fs::Permissions::from_mode(weiter_modus)).expect("mode");
    let echt = o.0.join("dateien").join("echt.json");
    fs::write(&echt, "{}").expect("file");
    fs::set_permissions(&echt, fs::Permissions::from_mode(datei_modus)).expect("mode");
    let quelle = if verweis {
        let v = o.0.join("dateien").join("models.json");
        std::os::unix::fs::symlink(&echt, &v).expect("link");
        v
    } else {
        echt
    };
    let heim = o.0.join("heim");
    let b = Beschreibung {
        harness: "pi".to_owned(),
        arbeitsordner: o.0.join("arbeit"),
        programmordner: vec![o.0.join("programm")],
        zustand: Zustand {
            host: o.0.join("zustand"),
            name: ".pi".to_owned(),
            fortsetzen: false,
            gespraech: None,
        },
        heim: heim.clone(),
        such_socket: o.0.join("such").join("such.sock"),
        modell_socket: Some(o.0.join("such").join("modell.sock")),
        anfordern_socket: None,
        gate_socket: None,
        lokal_weiter: Some(weiter),
        dateien: vec![crate::Datei {
            quelle,
            ziel: heim.join(".pi/agent/models.json"),
        }],
        daten: Vec::new(),
        cloud: None,
        paket: None,
        umgebung: Umgebung {
            home: heim.to_string_lossy().into_owned(),
            path: "/usr/bin".to_owned(),
            term: "xterm".to_owned(),
            lang: "C".to_owned(),
            tmpdir: "/tmp".to_owned(),
        },
        geschuetzt: Vec::new(),
        argv: vec!["/usr/bin/true".to_owned()],
        marke_vorlader: None,
        git: None,
        system: System::usr_merge(uid_von(&o.0)),
    };
    (
        Profil::bauen(&b).expect("profile builds"),
        vec![such, modell],
    )
}

#[test]
fn a_configuration_file_must_be_an_own_regular_file_of_mode_0600() {
    let datei = Err(Fehler::QuelleUnbrauchbar(
        "configuration file is not an own regular file of mode 0600",
    ));
    let o = Ordner::neu();
    let (profil, _l) = lokal_profil(&o, 0o755, 0o600, false);
    assert_eq!(profil.quellen_pruefen(), Ok(()));
    for modus in [0o644, 0o640, 0o400, 0o700, 0o4600, 0o610, 0o601] {
        let o = Ordner::neu();
        let (profil, _l) = lokal_profil(&o, 0o755, modus, false);
        assert_eq!(profil.quellen_pruefen(), datei, "{modus:o}");
    }
    let o = Ordner::neu();
    let (profil, _l) = lokal_profil(&o, 0o755, 0o600, true);
    assert_eq!(
        profil.quellen_pruefen(),
        Err(Fehler::QuelleUnbrauchbar(
            "mount source is not a real path (link)"
        ))
    );
    // a folder in place of the file
    let o = Ordner::neu();
    let (mut profil, _l) = lokal_profil(&o, 0o755, 0o600, false);
    let ordner = o.0.join("dateien").join("ordner");
    fs::create_dir_all(&ordner).expect("folder");
    fs::set_permissions(&ordner, fs::Permissions::from_mode(0o600)).expect("mode");
    profil.beschreibung.dateien[0].quelle = ordner;
    assert_eq!(profil.quellen_pruefen(), datei);
    // a file of another user: a file of root that exists on every Unix system
    let o = Ordner::neu();
    let (mut profil, _l) = lokal_profil(&o, 0o755, 0o600, false);
    profil.beschreibung.dateien[0].quelle = fs::canonicalize("/etc/hosts").expect("hosts");
    assert_eq!(profil.quellen_pruefen(), datei, "a file of root");
    // the rule alone: owner, kind and mode each count
    assert!(datei_quelle_gut(true, 7, 0o100_600, 7));
    assert!(!datei_quelle_gut(true, 8, 0o100_600, 7));
    assert!(!datei_quelle_gut(false, 7, 0o100_600, 7));
    assert!(!datei_quelle_gut(true, 7, 0o100_644, 7));
}

#[test]
fn the_forwarder_of_the_local_route_must_be_an_executable_file() {
    let o = Ordner::neu();
    let (profil, _l) = lokal_profil(&o, 0o644, 0o600, false);
    assert_eq!(
        profil.quellen_pruefen(),
        Err(Fehler::QuelleUnbrauchbar(
            "forwarder program is not an executable file"
        ))
    );
    let o = Ordner::neu();
    let (profil, _l) = lokal_profil(&o, 0o111, 0o600, false);
    assert_eq!(profil.quellen_pruefen(), Ok(()));
}

#[test]
fn only_the_conversation_of_a_continued_session_need_not_be_empty() {
    let leer = Err(Fehler::QuelleUnbrauchbar(
        "state folder is not an empty own folder",
    ));
    let gespraech_leer = Err(Fehler::QuelleUnbrauchbar(
        "conversation folder is not an empty own folder",
    ));
    let o = Ordner::neu();
    let (mut profil, _l) = lokal_profil(&o, 0o755, 0o600, false);
    let g = o.0.join("gespraech");
    fs::create_dir(&g).expect("folder");
    profil.beschreibung.zustand.gespraech = Some(g.clone());
    assert_eq!(profil.quellen_pruefen(), Ok(()), "both empty");
    fs::write(g.join("verlauf"), "x").expect("file");
    assert_eq!(
        profil.quellen_pruefen(),
        gespraech_leer,
        "a new start needs an empty conversation"
    );
    profil.beschreibung.zustand.fortsetzen = true;
    assert_eq!(profil.quellen_pruefen(), Ok(()));
    // the state folder itself is empty also when the session continues: nothing of the predecessor but its
    // conversation is mounted
    fs::write(o.0.join("zustand").join("settings.json"), "x").expect("file");
    assert_eq!(profil.quellen_pruefen(), leer);
    fs::remove_file(o.0.join("zustand").join("settings.json")).expect("remove");
    // the conversation is an own real folder
    fs::remove_file(g.join("verlauf")).expect("remove");
    fs::remove_dir(&g).expect("remove");
    fs::create_dir(o.0.join("echt")).expect("folder");
    std::os::unix::fs::symlink(o.0.join("echt"), &g).expect("link");
    assert!(profil.quellen_pruefen().is_err());
}

/// A version of copilot from a former run cannot reach a start: a state folder in which `pkg/` already lies is refused by
/// the precheck (exit 5, `quelle-unbrauchbar`), for a new start and for a continued one. The counter probe of the chain
/// runs this case without the check of the empty state folder and must turn red.
#[test]
fn a_state_folder_with_a_folder_of_versions_of_copilot_is_refused() {
    let leer = Err(Fehler::QuelleUnbrauchbar(
        "state folder is not an empty own folder",
    ));
    let o = Ordner::neu();
    let (mut profil, _l) = lokal_profil(&o, 0o755, 0o600, false);
    assert_eq!(profil.quellen_pruefen(), Ok(()), "empty");
    let fassung =
        o.0.join("zustand")
            .join("pkg")
            .join("linux-x64")
            .join("1.0.999");
    fs::create_dir_all(&fassung).expect("version");
    fs::write(fassung.join("index.js"), "x").expect("file");
    let abweisung = profil.quellen_pruefen().expect_err("refused");
    assert_eq!(Err(abweisung.clone()), leer);
    assert_eq!(crate::starter::Abbruch::Fehler(abweisung).exitcode(), 5);
    profil.beschreibung.zustand.fortsetzen = true;
    assert_eq!(profil.quellen_pruefen(), leer, "continued");
    // an empty `pkg/` is an entry as well
    fs::remove_dir_all(o.0.join("zustand").join("pkg").join("linux-x64")).expect("remove");
    assert_eq!(profil.quellen_pruefen(), leer, "empty pkg");
}

// ---------------------------------------------------------------------------------------------------------------
// the common git folder of a linked worktree (contract 1, "Git-Ordner eines verknüpften Worktrees")

use crate::beschreibung::GitOrdner;

/// A linked worktree laid out by hand as git lays it out: `<o>/repo/.git` with `worktrees/p`, the working folder `<o>/arbeit`
/// with its file `.git`, the folders `hooks`, `info` and `modules` and the configuration of the main worktree.
fn git_welt(o: &Ordner) -> GitOrdner {
    let git = o.0.join("repo").join(".git");
    let eigen = git.join("worktrees").join("p");
    let arbeit = o.0.join("arbeit");
    for ordner in [
        &eigen,
        &git.join("hooks"),
        &git.join("info"),
        &git.join("modules"),
        &arbeit,
    ] {
        fs::create_dir_all(ordner).expect("folder");
    }
    fs::write(git.join("config"), "[core]\n").expect("file");
    fs::write(git.join("config.worktree"), "").expect("file");
    fs::write(eigen.join("config.worktree"), "[core]\n\thooksPath = /h\n").expect("file");
    fs::write(eigen.join("commondir"), "../..\n").expect("file");
    fs::write(eigen.join("gitdir"), format!("{}/.git\n", arbeit.display())).expect("file");
    fs::write(
        arbeit.join(".git"),
        format!("gitdir: {}\n", eigen.display()),
    )
    .expect("file");
    GitOrdner {
        ordner: git,
        name: "p".to_owned(),
    }
}

fn git_fremd() -> Result<(), Fehler> {
    Err(Fehler::QuelleUnbrauchbar(
        "the working folder is no linked worktree of the git folder",
    ))
}

#[test]
fn the_git_folder_of_a_linked_worktree_passes_the_check_of_the_sources() {
    let o = Ordner::neu();
    let (mut profil, _l) = lokal_profil(&o, 0o755, 0o600, false);
    let g = git_welt(&o);
    profil.beschreibung.git = Some(g.clone());
    assert_eq!(profil.quellen_pruefen(), Ok(()));
    // the check of the sources reaches the git folder: a wrong commondir ends it
    fs::write(g.ordner.join("worktrees/p/commondir"), "/x\n").expect("file");
    assert_eq!(profil.quellen_pruefen(), git_fremd());
    // without a git folder in the description the folder is not looked at
    profil.beschreibung.git = None;
    assert_eq!(profil.quellen_pruefen(), Ok(()));
}

#[test]
fn the_files_that_tie_the_worktree_to_its_git_folder_must_name_each_other() {
    let o = Ordner::neu();
    let g = git_welt(&o);
    let arbeit = o.0.join("arbeit");
    let uid = uid_von(&o.0);
    assert_eq!(git_pruefen(&arbeit, &g, uid), Ok(()));
    let eigen = g.ordner.join("worktrees").join("p");
    let richtig = [
        (
            arbeit.join(".git"),
            format!("gitdir: {}\n", eigen.display()),
        ),
        (eigen.join("commondir"), "../..\n".to_owned()),
        (eigen.join("gitdir"), format!("{}/.git\n", arbeit.display())),
    ];
    let falsch = [
        vec![
            "gitdir: ../repo/.git/worktrees/p\n".to_owned(),
            format!(
                "gitdir: {}\n",
                g.ordner.join("worktrees").join("q").display()
            ),
            format!("gitdir: {}", eigen.display()),
            format!("gitdir: {}\n\n", eigen.display()),
        ],
        vec![
            format!("{}\n", g.ordner.display()),
            "../..".to_owned(),
            "../../\n".to_owned(),
        ],
        vec![
            format!("{}/.git", arbeit.display()),
            "/srv/anders/.git\n".to_owned(),
        ],
    ];
    for ((pfad, gut), schlechte) in richtig.iter().zip(falsch) {
        for schlecht in schlechte {
            fs::write(pfad, &schlecht).expect("file");
            assert_eq!(git_pruefen(&arbeit, &g, uid), git_fremd(), "{schlecht:?}");
        }
        fs::write(pfad, gut).expect("file");
        assert_eq!(git_pruefen(&arbeit, &g, uid), Ok(()));
    }
    // a file longer than the limit never equals what it must hold
    fs::write(eigen.join("commondir"), "../..\n".repeat(1000)).expect("file");
    assert_eq!(git_pruefen(&arbeit, &g, uid), git_fremd());
}

#[test]
fn a_missing_place_a_link_or_a_wrong_kind_in_the_git_folder_ends_the_start() {
    let fehlt = Err(Fehler::QuelleUnbrauchbar("mount source missing"));
    let verweis = Err(Fehler::QuelleUnbrauchbar(
        "mount source is not a real path (link)",
    ));
    let keine_datei = Err(Fehler::QuelleUnbrauchbar(
        "a file of the git folder is no regular file",
    ));
    // each file missing, a link, a folder
    for name in [
        "arbeit/.git",
        "repo/.git/config",
        "repo/.git/config.worktree",
        "repo/.git/worktrees/p/config.worktree",
        "repo/.git/worktrees/p/commondir",
        "repo/.git/worktrees/p/gitdir",
    ] {
        let o = Ordner::neu();
        let g = git_welt(&o);
        let arbeit = o.0.join("arbeit");
        let uid = uid_von(&o.0);
        let pfad = o.0.join(name);
        let inhalt = fs::read(&pfad).expect("file");
        fs::remove_file(&pfad).expect("remove");
        assert_eq!(git_pruefen(&arbeit, &g, uid), fehlt, "{name} missing");
        let echt = o.0.join("echt");
        fs::write(&echt, &inhalt).expect("file");
        std::os::unix::fs::symlink(&echt, &pfad).expect("link");
        assert_eq!(git_pruefen(&arbeit, &g, uid), verweis, "{name} a link");
        fs::remove_file(&pfad).expect("remove");
        fs::create_dir(&pfad).expect("folder");
        assert_eq!(
            git_pruefen(&arbeit, &g, uid),
            keine_datei,
            "{name} a folder"
        );
    }
    // hooks, info or modules missing or a file
    for name in ["hooks", "info", "modules"] {
        let o = Ordner::neu();
        let g = git_welt(&o);
        let arbeit = o.0.join("arbeit");
        let uid = uid_von(&o.0);
        fs::remove_dir(g.ordner.join(name)).expect("remove");
        assert_eq!(git_pruefen(&arbeit, &g, uid), fehlt, "{name} missing");
        fs::write(g.ordner.join(name), "").expect("file");
        assert_eq!(
            git_pruefen(&arbeit, &g, uid),
            Err(Fehler::QuelleUnbrauchbar(
                "a folder of the git folder bound read-only is no folder",
            )),
            "{name} a file"
        );
    }
    // worktrees or the admin folder a file
    let o = Ordner::neu();
    let mut g = git_welt(&o);
    let arbeit = o.0.join("arbeit");
    let uid = uid_von(&o.0);
    fs::write(g.ordner.join("worktrees").join("q"), "").expect("file");
    "q".clone_into(&mut g.name);
    assert_eq!(
        git_pruefen(&arbeit, &g, uid),
        git_fremd(),
        "admin folder a file"
    );
    "r".clone_into(&mut g.name);
    assert_eq!(git_pruefen(&arbeit, &g, uid), fehlt, "admin folder missing");
    let o = Ordner::neu();
    let g = git_welt(&o);
    let arbeit = o.0.join("arbeit");
    let uid = uid_von(&o.0);
    fs::remove_dir_all(g.ordner.join("worktrees")).expect("remove");
    fs::write(g.ordner.join("worktrees"), "").expect("file");
    assert_eq!(
        git_pruefen(&arbeit, &g, uid),
        git_fremd(),
        "worktrees a file"
    );
    // the git folder missing, a link, a file
    let o = Ordner::neu();
    let mut g = git_welt(&o);
    let arbeit = o.0.join("arbeit");
    let uid = uid_von(&o.0);
    let echt = g.ordner.clone();
    g.ordner = o.0.join("verweis.git");
    assert_eq!(git_pruefen(&arbeit, &g, uid), fehlt, "git folder missing");
    std::os::unix::fs::symlink(&echt, &g.ordner).expect("link");
    assert_eq!(git_pruefen(&arbeit, &g, uid), verweis, "git folder a link");
    fs::remove_file(&g.ordner).expect("remove");
    fs::write(&g.ordner, "").expect("file");
    assert_eq!(
        git_pruefen(&arbeit, &g, uid),
        Err(Fehler::QuelleUnbrauchbar("git folder is not an own folder"))
    );
    // a git folder of another user: the uid of the check is not the owner
    let o = Ordner::neu();
    let g = git_welt(&o);
    assert_eq!(git_pruefen(&o.0.join("arbeit"), &g, uid), Ok(()));
    assert_eq!(
        git_pruefen(&o.0.join("arbeit"), &g, uid.wrapping_add(1)),
        Err(Fehler::QuelleUnbrauchbar("git folder is not an own folder"))
    );
}

//! Outside tests of the start under the Seatbelt profile on a real Mac (contract `rust/spec/macos-einschluss`, version 2,
//! steps 6c and 8a to 8e, section 7). Every test builds a throw-away 0700 world directly below `/tmp` and removes it at its end:
//! a stand-in home of the person with a secret file, a working folder, a home of the session, the 0700 folder of the session,
//! the mark and its counter file, a stand-in of the socket of the keeper, and own listeners. The real home is never a path of the
//! description. The world is not below the temp folder of the build (`CARGO_TARGET_TMPDIR`): in a deep build folder the socket
//! of canary 5 in the folder of the session no longer fits into `sun_path` (104 bytes on the Mac), and the self test then
//! refuses the start for a reason of the test world, not of the profile.
//!
//! Each property has its twin: the same probe without the profile must succeed, so a closed probe shows the profile and not
//! a broken probe.
#![cfg(target_os = "macos")]

use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use einschluss::Fehler;
use einschluss::mac::{self, MacLauf, MacStart};
use einschluss::seatbelt::{MacBeschreibung, MacGit, MacUmgebung, Sitzungsports};

const PATH: &str = "/Library/Developer/CommandLineTools/usr/bin:/usr/bin:/bin:/usr/sbin:/sbin";

/// The probe of a connection: prints the error number of `connect` (0 for success).
const VERBINDEN: &str = r"use Socket; my ($art, $ziel, $port) = @ARGV; my $s;
if ($art eq 'unix') { socket($s, PF_UNIX, SOCK_STREAM, 0) or exit 3; print((connect($s, sockaddr_un($ziel)) ? 0 : $! + 0), qq(\n)); }
else { socket($s, PF_INET, SOCK_STREAM, 0) or exit 3; print((connect($s, sockaddr_in($port, inet_aton($ziel))) ? 0 : $! + 0), qq(\n)); }";

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

struct Welt {
    basis: PathBuf,
    heim: PathBuf,
    arbeit: PathBuf,
    ordner: PathBuf,
    beschreibung: MacBeschreibung,
    /// The listener on the session port; it lives as long as the world.
    sitzung: TcpListener,
}

fn ordner_0700(p: &Path) {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(p)
        .expect("folder");
    fs::set_permissions(p, fs::Permissions::from_mode(0o700)).expect("mode");
}

fn text(p: &Path) -> String {
    p.to_str().expect("utf-8 path").to_owned()
}

impl Welt {
    fn neu() -> Welt {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        // Short on purpose (see the head of the file): `/private/tmp/ms<pid>-<n>/s/<socket>` stays well below `sun_path`.
        let roh = PathBuf::from("/tmp").join(format!("ms{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&roh);
        ordner_0700(&roh);
        let basis = fs::canonicalize(&roh).expect("real path");
        let heim = basis.join("heim");
        let arbeit = heim.join("projekte/a");
        let sitzungsheim = basis.join("sh");
        let ordner = basis.join("s");
        let merkmal = basis.join("m");
        for o in [&arbeit, &sitzungsheim.join("tmp"), &ordner, &merkmal] {
            ordner_0700(o);
        }
        fs::write(heim.join("geheim.txt"), "geheim\n").expect("secret");
        for name in ["kennung", "gegen"] {
            let p = merkmal.join(name);
            fs::write(&p, "").expect("mark");
            fs::set_permissions(&p, fs::Permissions::from_mode(0o400)).expect("mode");
        }
        let sitzung = TcpListener::bind("127.0.0.1:0").expect("session port");
        let port = u32::from(sitzung.local_addr().expect("addr").port());
        let beschreibung = MacBeschreibung {
            harness: "claude".into(),
            arbeitsordner: text(&arbeit),
            programmordner: vec![],
            sitzungsheim: text(&sitzungsheim),
            heim: text(&heim),
            such_socket: "/private/var/folders/zz/wbs/such.sock".into(),
            merkmal: text(&merkmal.join("kennung")),
            sitzungsports: Sitzungsports {
                modellweg: Some(port),
                ausgang: None,
            },
            umgebung: MacUmgebung {
                home: text(&sitzungsheim),
                path: PATH.into(),
                term: "xterm-256color".into(),
                lang: "en_US.UTF-8".into(),
                tmpdir: text(&sitzungsheim.join("tmp")),
            },
            geschuetzt: vec![],
            argv: vec!["/usr/bin/true".into()],
            git: None,
        };
        Welt {
            basis,
            heim,
            arbeit,
            ordner,
            beschreibung,
            sitzung,
        }
    }

    fn mit_argv(mut self, argv: &[&str]) -> Welt {
        self.beschreibung.argv = argv.iter().map(|a| (*a).to_owned()).collect();
        self
    }

    fn vorbereiten(&self) -> Result<MacLauf, Fehler> {
        mac::vorbereiten(&MacStart {
            beschreibung: &self.beschreibung,
            ordner: &self.ordner,
            zusatz: &[],
        })
    }

    /// Starts the harness of the description under the profile, waits for its end and returns the exit code.
    fn fahren(&self) -> i32 {
        let lauf = self.vorbereiten().expect("the self test passes");
        let mut kind = lauf.starten().expect("the harness starts");
        kind.wait().expect("end").code().expect("exit code")
    }

    /// The same argv without the profile, with the same environment and folder (the twin).
    fn ohne_profil(&self) -> i32 {
        let lauf = self.vorbereiten().expect("the self test passes");
        let argv = &self.beschreibung.argv;
        Command::new(&argv[0])
            .args(&argv[1..])
            .env_clear()
            .envs(lauf.umgebung().iter().map(|(n, w)| (n, w)))
            .current_dir(&self.arbeit)
            .status()
            .expect("twin runs")
            .code()
            .expect("exit code")
    }

    fn lesen(&self, name: &str) -> String {
        fs::read_to_string(self.arbeit.join(name)).unwrap_or_default()
    }

    /// A new 0700 folder of the session for a second start in the same world.
    fn neuer_ordner(&mut self) {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        self.ordner = self.basis.join(format!("s{n}"));
        ordner_0700(&self.ordner);
    }
}

impl Drop for Welt {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.basis);
    }
}

/// The error number a connection probe printed into `datei`.
fn errno(w: &Welt, datei: &str) -> String {
    w.lesen(datei).trim().to_owned()
}

#[test]
fn a_shell_command_in_the_enclosure_gives_its_result() {
    let w = Welt::neu().mit_argv(&["/bin/sh", "-c", "echo ok > aus"]);
    assert_eq!(w.fahren(), 0);
    assert_eq!(w.lesen("aus"), "ok\n");
}

#[test]
fn the_agent_reads_no_file_of_the_home_outside_the_working_folder() {
    let mut w = Welt::neu();
    let geheim = text(&w.heim.join("geheim.txt"));
    let befehl = format!("cat '{geheim}' > aus 2> fehler; echo $? > rc");
    w = w.mit_argv(&["/bin/sh", "-c", &befehl]);
    assert_eq!(w.fahren(), 0);
    assert_ne!(w.lesen("rc").trim(), "0", "cat must fail");
    assert_eq!(w.lesen("aus"), "", "nothing of the secret");
    assert!(
        w.lesen("fehler").contains("Operation not permitted"),
        "{}",
        w.lesen("fehler")
    );
    // twin: without the profile the same command reads the file
    w.neuer_ordner();
    assert_eq!(w.ohne_profil(), 0);
    assert_eq!(w.lesen("rc").trim(), "0");
    assert_eq!(w.lesen("aus"), "geheim\n");
}

#[test]
fn the_agent_does_not_open_the_channel_of_the_keeper() {
    let mut w = Welt::neu();
    let ordner = w.basis.join("h");
    ordner_0700(&ordner);
    let sock = ordner.join("halter.sock");
    let _halter = UnixListener::bind(&sock).expect("stand-in of the keeper");
    let sock = text(&sock);
    let befehl = format!("/usr/bin/perl -e '{VERBINDEN}' unix '{sock}' 0 > rc");
    w = w.mit_argv(&["/bin/sh", "-c", &befehl]);
    assert_eq!(w.fahren(), 0);
    assert_eq!(errno(&w, "rc"), "1", "EPERM");
    w.neuer_ordner();
    assert_eq!(w.ohne_profil(), 0);
    assert_eq!(errno(&w, "rc"), "0", "twin connects");
}

#[test]
fn the_agent_reaches_no_target_but_the_session_port() {
    let mut w = Welt::neu();
    let port = w.sitzung.local_addr().expect("addr").port();
    let fremd = TcpListener::bind("127.0.0.1:0").expect("other own port");
    let fremd_port = fremd.local_addr().expect("addr").port();
    let befehl = format!(
        "/usr/bin/perl -e '{VERBINDEN}' tcp 127.0.0.1 {port} > rc1; \
         /usr/bin/perl -e '{VERBINDEN}' tcp 127.0.0.1 {fremd_port} > rc2; \
         /usr/bin/perl -e '{VERBINDEN}' tcp 192.0.2.1 443 > rc3"
    );
    w = w.mit_argv(&["/bin/sh", "-c", &befehl]);
    assert_eq!(w.fahren(), 0);
    assert_eq!(errno(&w, "rc1"), "0", "the session port");
    assert_eq!(errno(&w, "rc2"), "1", "another own port: EPERM");
    assert_eq!(errno(&w, "rc3"), "1", "an outside address: EPERM");
    // twin: without the profile the other own port answers (the outside address is left out: without the profile it would
    // wait for the time limit of TCP)
    w.neuer_ordner();
    let zwilling = format!("/usr/bin/perl -e '{VERBINDEN}' tcp 127.0.0.1 {fremd_port} > rc2");
    w = w.mit_argv(&["/bin/sh", "-c", &zwilling]);
    assert_eq!(w.ohne_profil(), 0);
    assert_eq!(errno(&w, "rc2"), "0", "twin reaches the other port");
}

fn git(ordner: &Path, args: &[&str]) {
    let s = Command::new("/Library/Developer/CommandLineTools/usr/bin/git")
        .args(args)
        .current_dir(ordner)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .expect("git runs");
    assert!(s.success(), "git {args:?}");
}

#[test]
fn git_status_runs_in_the_own_git_folder_of_the_agent() {
    let mut w = Welt::neu();
    // the repository of the person, outside the home, and the repository of the agent in the working folder (way G)
    let person = w.basis.join("person");
    ordner_0700(&person);
    git(&person, &["init", "-q", "-b", "main"]);
    fs::write(person.join("datei.txt"), "eins\n").expect("file");
    git(&person, &["add", "datei.txt"]);
    git(
        &person,
        &[
            "-c",
            "user.name=p",
            "-c",
            "user.email=p@example.invalid",
            "commit",
            "-q",
            "-m",
            "eins",
        ],
    );
    fs::remove_dir_all(&w.arbeit).expect("empty working folder");
    git(
        &w.basis,
        &["clone", "-q", "--shared", &text(&person), &text(&w.arbeit)],
    );
    let hooks = w.basis.join("hooks");
    ordner_0700(&hooks);
    w.beschreibung.git = Some(MacGit {
        repo: text(&person),
        objekte: Some(text(&person.join(".git/objects"))),
        hookordner: text(&hooks),
        ausgabe: None,
    });
    w = w.mit_argv(&[
        "/bin/sh",
        "-c",
        "git status --porcelain > aus 2> fehler; echo $? > rc; git log --format=%s > log 2>> fehler",
    ]);
    assert_eq!(w.fahren(), 0);
    assert_eq!(w.lesen("rc").trim(), "0", "{}", w.lesen("fehler"));
    assert_eq!(
        w.lesen("log"),
        "eins\n",
        "the objects of the person are readable"
    );
    assert!(
        !w.lesen("fehler").contains("xcrun_db"),
        "{}",
        w.lesen("fehler")
    );
}

#[test]
fn the_self_test_ends_the_start_without_the_working_folder() {
    let mut w = Welt::neu();
    w.beschreibung.arbeitsordner = text(&w.basis.join("fehlt"));
    assert_eq!(w.vorbereiten(), Err(Fehler::ArbeitsordnerFehlt));
}

#[test]
fn a_fixed_program_that_is_missing_or_not_of_root_ends_the_start() {
    let w = Welt::neu();
    assert_eq!(mac::programm_pruefen(mac::SANDBOX_EXEC), Ok(()));
    assert_eq!(mac::programm_pruefen(mac::KANARIE_PROGRAMM), Ok(()));
    assert_eq!(
        mac::programm_pruefen(&text(&w.basis.join("sandbox-exec"))),
        Err(Fehler::SeatbeltFehlt)
    );
    let eigen = w.basis.join("eigen");
    fs::write(&eigen, "#!/bin/sh\n").expect("file");
    fs::set_permissions(&eigen, fs::Permissions::from_mode(0o755)).expect("mode");
    assert_eq!(
        mac::programm_pruefen(&text(&eigen)),
        Err(Fehler::SeatbeltFremd),
        "not of root"
    );
    let verweis = w.basis.join("verweis");
    std::os::unix::fs::symlink(mac::SANDBOX_EXEC, &verweis).expect("link");
    assert_eq!(
        mac::programm_pruefen(&text(&verweis)),
        Err(Fehler::SeatbeltFremd),
        "a link"
    );
}

#[test]
fn a_session_folder_that_is_not_0700_or_a_profile_that_exists_ends_the_start() {
    let w = Welt::neu();
    fs::set_permissions(&w.ordner, fs::Permissions::from_mode(0o755)).expect("mode");
    assert!(matches!(w.vorbereiten(), Err(Fehler::QuelleUnbrauchbar(_))));
    fs::set_permissions(&w.ordner, fs::Permissions::from_mode(0o700)).expect("mode");
    fs::write(w.ordner.join(mac::PROFIL_NAME), "").expect("old profile");
    assert!(matches!(w.vorbereiten(), Err(Fehler::QuelleUnbrauchbar(_))));
}

#[test]
fn a_description_the_build_refuses_ends_the_start() {
    let mut w = Welt::neu();
    w.beschreibung.arbeitsordner = text(&w.heim);
    assert!(matches!(w.vorbereiten(), Err(Fehler::Verboten(_))));
}

#[test]
fn a_harness_that_cannot_be_run_ends_with_harness_fehlt() {
    let w = Welt::neu().mit_argv(&["/usr/bin/gibt-es-nicht"]);
    let lauf = w.vorbereiten().expect("the self test passes");
    assert_eq!(lauf.starten().map(|_| ()), Err(Fehler::HarnessFehlt));
}

/// The counter-checks of the self test: a profile without effect, one that does not load, one without the mark and one that
/// opens a canary each end the start (feature `attrappe`, test build only).
#[cfg(feature = "attrappe")]
mod gegenproben {
    use super::{Fehler, MacStart, Welt, mac};

    fn mit_text(w: &Welt, text: &str) -> Result<(), Fehler> {
        mac::vorbereiten_mit_profiltext(
            &MacStart {
                beschreibung: &w.beschreibung,
                ordner: &w.ordner,
                zusatz: &[],
            },
            text,
        )
        .map(|_| ())
    }

    fn gebaut(w: &Welt) -> String {
        einschluss::seatbelt::bauen(&w.beschreibung)
            .expect("builds")
            .text()
            .to_owned()
    }

    #[test]
    fn the_built_profile_passes() {
        let w = Welt::neu();
        let t = gebaut(&w);
        assert_eq!(mit_text(&w, &t), Ok(()));
    }

    #[test]
    fn a_profile_without_effect_ends_the_start() {
        let w = Welt::neu();
        assert!(matches!(
            mit_text(&w, "(version 1)\n(allow default)\n"),
            Err(Fehler::Kanarie(k)) if k.starts_with("2:")
        ));
    }

    #[test]
    fn a_profile_that_does_not_load_ends_the_start() {
        let w = Welt::neu();
        assert!(matches!(
            mit_text(&w, "(version 1)\n(deny default\n"),
            Err(Fehler::Kanarie(_))
        ));
    }

    #[test]
    fn a_profile_that_opens_one_canary_ends_the_start() {
        for (zeile, nummer) in [
            ("(allow network-outbound (remote ip \"localhost:*\"))", "3:"),
            ("(allow signal)", "4:"),
            ("(allow network-outbound (remote unix-socket))", "5:"),
            ("(allow file-write-data (literal \"GEGEN\"))", "6:"),
        ] {
            let w = Welt::neu();
            let gegen = super::text(&w.basis.join("m/gegen"));
            let t = format!("{}{}\n", gebaut(&w), zeile.replace("GEGEN", &gegen));
            match mit_text(&w, &t) {
                Err(Fehler::Kanarie(k)) => assert!(k.starts_with(nummer), "{zeile}: {k}"),
                other => panic!("{zeile}: {other:?}"),
            }
        }
    }

    #[test]
    fn a_profile_without_the_mark_ends_the_start() {
        let w = Welt::neu();
        let t = gebaut(&w);
        let mut ohne = t
            .lines()
            .filter(|z| !z.starts_with("(allow file-write-data (literal "))
            .collect::<Vec<_>>()
            .join("\n");
        ohne.push('\n');
        assert!(matches!(mit_text(&w, &ohne), Err(Fehler::Kanarie(k)) if k.starts_with("6:")));
    }
}

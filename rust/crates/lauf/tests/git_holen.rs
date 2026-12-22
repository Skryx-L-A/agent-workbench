//! The work of an agent comes to the person, with the real `werkbank-lauf`, the real `bwrap` and real git (contract 1, section
//! "Eigener Git-Ordner des Agenten", points 12 and 14). The harness is `pi` of the test world as a shell script that commits.
//!
//! The forwarder of the enclosure comes from `vorbau`. The cases need a host where `bwrap` may make a user namespace.

#![cfg(all(feature = "pruefbau", target_os = "linux"))]

mod gemeinsam;
mod vorbau;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use gemeinsam::{Lauf, Welt, datei, kopie};
use serde_json::{Value, json};

/// git for the set-up and the checks: no configuration of the system or of the user, an identity of the test.
fn g(ordner: &Path, args: &[&str]) -> String {
    let aus = Command::new(lauf::git_ordner::GIT)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(ordner)
        .args(["-c", "user.name=t", "-c", "user.email=t"])
        .args(["-c", "init.defaultBranch=main"])
        .args(args)
        .output()
        .expect("git");
    assert!(
        aus.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&aus.stderr)
    );
    String::from_utf8(aus.stdout)
        .expect("utf-8")
        .trim_end()
        .to_owned()
}

struct Fall {
    w: Welt,
    person: PathBuf,
    arbeit: PathBuf,
}

impl Fall {
    /// A repository of the person as `einrichtung-umstellen` leaves it, the hook folder and the empty folder of the agent.
    fn neu() -> Fall {
        gemeinsam::userns_voraussetzung();
        let mut w = Welt::neu();
        w.bwrap = None;
        kopie(
            &vorbau::weiter(gemeinsam::LAUF).to_string_lossy(),
            &w.bin.join("einschluss-weiter"),
        );
        w.lokal();
        let person = w.wurzel.join("srv/person");
        let hooks = w.wurzel.join("srv/hooks");
        let arbeit = w.wurzel.join("home/beispiel/projekt");
        fs::remove_dir_all(&arbeit).expect("remove");
        for o in [&person, &hooks, &arbeit] {
            fs::create_dir_all(o).expect("folder");
        }
        g(&person, &["init", "-q"]);
        g(&person, &["commit", "-q", "--allow-empty", "-m", "a"]);
        let konto = rustix::process::getuid().as_raw().wrapping_add(1);
        for n in ["pre-push", "pre-commit"] {
            datei(&hooks.join(n), b"#!/bin/sh\nexit 1\n", 0o755);
        }
        let hook = json!({
            "fassung": 1, "konto": konto.to_string(),
            "optionen": w.wurzel.join("optionen.json"), "pflichten": w.wurzel.join("pflichten.json"),
        });
        datei(&hooks.join("hook.json"), hook.to_string().as_bytes(), 0o644);
        for o in [&w.wurzel.join("srv"), &hooks, &person, &person.join(".git")] {
            fs::set_permissions(o, fs::Permissions::from_mode(0o755)).expect("mode");
        }
        for (k, v) in [
            ("core.hooksPath", hooks.to_str().expect("utf-8")),
            ("werkbank.agentenrefs", "erlaubt"),
            ("user.name", "Ada L"),
            ("user.email", "ada@example.org"),
        ] {
            g(&person, &["config", k, v]);
        }
        let config = person.join(".git/config");
        fs::set_permissions(config, fs::Permissions::from_mode(0o644)).expect("mode");
        let pfad = w.bin.join("lauf.json");
        let mut konfig: Value =
            serde_json::from_slice(&fs::read(&pfad).expect("file")).expect("json");
        konfig["ausfuhrtor"] = json!({"hookordner": hooks, "konto": konto});
        datei(&pfad, konfig.to_string().as_bytes(), 0o644);
        Fall { w, person, arbeit }
    }

    /// One start: the harness runs `skript` in the working folder.
    fn start(&self, sitzung: &str, skript: &str, env: &[(&str, &str)]) -> Lauf {
        self.w.pi_shell(&format!(
            "#!/bin/sh\n\
             case \" $* \" in *' --list-models '*) echo \"wb-gate: geladen $(head -c 32 /dev/fd/8)\" >&2; exit 0;; esac\n\
             {skript}\n"
        ));
        let start = json!({
            "fassung": 2, "sitzung": sitzung, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-beispiel",
            "kunde": "k-beispiel", "arbeitsordner": self.arbeit, "effort": null, "name": null, "fortsetzung_von": null,
            "git": {"repo": self.person, "name": "agent-1", "grundzweig": "main"},
        });
        // the service gives every session a start folder of its own
        for e in fs::read_dir(&self.w.start).expect("folder") {
            fs::remove_file(e.expect("entry").path()).expect("remove");
        }
        let ort = self.w.startdatei();
        datei(&ort, start.to_string().as_bytes(), 0o600);
        let env: Vec<(String, String)> = env
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect();
        self.w.lauf(&[ort.to_string_lossy().into_owned()], &env)
    }

    fn geholt(&self) -> String {
        g(
            &self.person,
            &[
                "for-each-ref",
                "--format=%(refname) %(subject)",
                "refs/agenten/agent-1/zweige",
            ],
        )
    }

    /// What lies in the folder of the agent in the state folder.
    fn ablage(&self) -> (PathBuf, Vec<String>) {
        let ordner = fs::read_dir(self.w.zustand.join("agenten"))
            .expect("folder")
            .map(|e| e.expect("entry").path())
            .find(|p| p.is_dir())
            .expect("folder of the agent");
        let mut namen: Vec<String> = fs::read_dir(&ordner)
            .expect("folder")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        namen.sort();
        (ordner, namen)
    }
}

const COMMIT: &str = "echo x > datei && git add datei && git commit -q --no-verify -m eins";

/// The work comes over, the exit code stays the one of the harness, and the harness sees nothing of the folder for the bundle.
/// The second start passes the checks of the repository in the enclosure.
#[test]
fn the_work_comes_to_the_person_and_the_exit_stays_the_one_of_the_harness() {
    let f = Fall::neu();
    let zustand = f.w.zustand.join("agenten");
    let skript = format!(
        "{COMMIT} || exit 9\n[ ! -e '{}' ] || exit 8\nexit 7",
        zustand.display()
    );
    let lauf = f.start("s-1", &skript, &[]);
    assert_eq!(lauf.exit(), Some(7), "{}{}", lauf.stderr(), lauf.stdout());
    assert_eq!(lauf.stderr(), "");
    assert_eq!(f.geholt(), "refs/agenten/agent-1/zweige/main eins");
    assert_eq!(f.ablage().1, Vec::<String>::new());
    let lauf = f.start("s-2", "mkdir -p innen/.git; exit 0", &[]);
    assert_eq!(lauf.exit(), Some(0), "{}", lauf.stderr());
    let innen = f.arbeit.join("innen/.git");
    assert_eq!(
        lauf.stderr(),
        format!(
            "lauf.git_inneres_repo: Inneres Repo im Ordner des Agenten\nlauf.git_pfad: {}\n",
            innen.display()
        )
    );
    let lauf = f.start("s-3", "exit 0", &[]);
    assert_eq!(lauf.exit(), Some(69));
    assert!(
        lauf.stderr().starts_with("lauf.git_inneres_repo: "),
        "{}",
        lauf.stderr()
    );
}

/// The programs the agent names in the configuration of his repository run in the enclosure at most, never on the host: their mark
/// lies in a folder only the host has. Counter-probe: one plain `git status` of the host in his folder makes it.
#[test]
fn no_program_of_the_agent_runs_on_the_host() {
    let f = Fall::neu();
    let marke = f.w.wurzel.join("marke");
    let programm = format!("touch {}", marke.display());
    let skript = format!(
        "{COMMIT}\n\
         for k in core.fsmonitor uploadpack.packObjectsHook core.sshCommand core.alternateRefsCommand; do git config $k '{programm}; false'; done\n\
         for h in post-checkout reference-transaction pre-push post-index-change; do printf '#!/bin/sh\\n{programm}\\n' > .git/hooks/$h; chmod 755 .git/hooks/$h; done\n\
         git config core.hooksPath \"$PWD/.git/hooks\""
    );
    for sitzung in ["s-1", "s-2"] {
        let skript = if sitzung == "s-1" {
            skript.as_str()
        } else {
            "exit 0"
        };
        let lauf = f.start(sitzung, skript, &[]);
        assert_eq!((lauf.exit(), lauf.stderr()), (Some(0), String::new()));
        assert_eq!(f.geholt(), "refs/agenten/agent-1/zweige/main eins");
        assert!(
            !marke.exists(),
            "{sitzung}: a program of the agent ran on the host"
        );
    }
    g(&f.arbeit, &["status"]);
    assert!(marke.exists(), "the counter-probe makes the mark");
}

#[test]
fn a_session_without_a_commit_says_so() {
    let f = Fall::neu();
    let lauf = f.start("s-1", "exit 0", &[]);
    assert_eq!(lauf.exit(), Some(0), "{}", lauf.stderr());
    assert_eq!(
        lauf.stderr(),
        "lauf.git_hinweis: keine neuen Commits des Agenten\n"
    );
    assert_eq!(f.geholt(), "");
}

/// A hard end between the bundle and the fetch: the bundle stays; `holen --buendel` fetches it, and so does the next start. The
/// switch works only with the variable of the test environment.
#[test]
fn after_a_hard_end_the_call_holen_or_the_next_start_fetches() {
    let hart = [("WB_TESTUMGEBUNG", "1"), ("WB_TEST_HARTES_ENDE", "1")];
    for mit_holen in [true, false] {
        let f = Fall::neu();
        let lauf = f.start("s-1", COMMIT, &hart);
        assert_eq!(lauf.ausgabe.status.signal(), Some(9), "{}", lauf.stderr());
        assert_eq!(f.geholt(), "");
        let (ablage, namen) = f.ablage();
        assert_eq!(namen, ["ausgabe"]);
        if mit_holen {
            let buendel = ablage.join("ausgabe/agent-1.bundle");
            let args = ["holen", "--buendel", buendel.to_str().expect("utf-8")].map(str::to_owned);
            let lauf = f.w.lauf(&args, &[]);
            assert_eq!((lauf.exit(), lauf.stderr()), (Some(0), String::new()));
        } else {
            let lauf = f.start("s-2", "exit 0", &[]);
            assert_eq!((lauf.exit(), lauf.stderr()), (Some(0), String::new()));
        }
        assert_eq!(f.geholt(), "refs/agenten/agent-1/zweige/main eins");
        assert_eq!(f.ablage().1, Vec::<String>::new());
    }
    let f = Fall::neu();
    let lauf = f.start("s-1", COMMIT, &hart[1..]);
    assert_eq!(lauf.exit(), Some(0), "{}", lauf.stderr());
    assert_eq!(f.geholt(), "refs/agenten/agent-1/zweige/main eins");
}

/// The limit of the size from the test environment: the message names the reason, the exit stays the one of the harness, and the
/// next start without it fetches the work.
#[test]
fn a_bundle_over_the_limit_is_a_message_and_the_work_stays() {
    let f = Fall::neu();
    let env = [("WB_TESTUMGEBUNG", "1"), ("WB_TEST_BUENDEL_MAX", "10")];
    let lauf = f.start("s-1", COMMIT, &env);
    assert_eq!(lauf.exit(), Some(0), "{}", lauf.stderr());
    assert_eq!(
        lauf.stderr(),
        format!(
            "lauf.git_buendel: Arbeit des Agenten nicht geholt\nlauf.git_buendel grund=groesse\nlauf.git_pfad: {}\n",
            f.arbeit.display()
        )
    );
    assert_eq!(f.geholt(), "");
    let lauf = f.start("s-2", "exit 0", &[]);
    assert_eq!((lauf.exit(), lauf.stderr()), (Some(0), String::new()));
    assert_eq!(f.geholt(), "refs/agenten/agent-1/zweige/main eins");
}

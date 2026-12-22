//! Outside test of the adapter git (contract `rust/spec/git-adapter/README.md`, sections 8 and 9): a real `git` of the
//! session works through the front and the holder part against a test server on its own loopback port. The server takes only
//! `authorization: Basic base64(oauth2:<synthetic value>)` and serves git through `git http-backend`. The session holds only
//! the placeholder. Never a real service; Linux build host only (Apple git 2.54 runs hooks from the configuration).
#![cfg(unix)]
#![allow(
    clippy::many_single_char_names,
    reason = "a, o, w, s, l: request, output, world, stream, listener"
)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use halter::b64;
use halter::geheim::Geheim;
use halter::git::{self, Aktualisierung, Anfrage, Freigaben, Halterteil, Konfig};
use halter::gitflow;
use halter::leck;

/// The synthetic value; never a real token.
const WERT: &str = "synth-git-wert-9c4e1b7a05d3f826";
const P1: &str = "wbgit_5e1a0c9b7d3f4a2e8c6b1d0f9a7e3c51";
const P2: &str = "wbgit_00000000000000000000000000000002";
const PROJEKT: &str = "gruppe/repo";
/// The stable id of the repository at the server (`repo_id`).
const REPO_ID: &str = "4711";
const NULL: &str = "0000000000000000000000000000000000000000";

fn erwartet() -> String {
    format!(
        "Basic {}",
        b64::kodieren(format!("oauth2:{WERT}").as_bytes())
    )
}

/// Approvals of the test, bound as the decision point binds them (`kennung`, `art`, `repo_id`, `ref`, `alt`, `neu`), matched
/// with [`git::zuordnen`]; each is used once. `offen` keeps the push options of the approvals issued last, as the workflow
/// hands them to `git push -o`.
#[derive(Default)]
struct Liste {
    bindungen: Mutex<Vec<git::Bindung>>,
    offen: Mutex<Vec<String>>,
    zaehler: AtomicUsize,
}

impl Liste {
    fn binden(&self, art: git::Art, zweig: &str, alt: &str, neu: &str) -> String {
        let n = self.zaehler.fetch_add(1, Ordering::SeqCst) + 1;
        let kennung = format!("fg-{}-{n}", art.text());
        self.bindungen.lock().expect("lock").push(git::Bindung {
            kennung: kennung.clone(),
            art,
            repo_id: REPO_ID.to_owned(),
            r#ref: format!("refs/heads/{zweig}"),
            alt: alt.to_owned(),
            neu: neu.to_owned(),
        });
        let option = match art {
            git::Art::Push => git::OPTION_PUSH,
            git::Art::Jira => git::OPTION_JIRA,
        };
        self.offen
            .lock()
            .expect("lock")
            .push(format!("{option}{kennung}"));
        kennung
    }

    fn erteilen(&self, zweig: &str, alt: &str, neu: &str) -> String {
        self.binden(git::Art::Push, zweig, alt, neu)
    }

    fn zahl(&self) -> usize {
        self.bindungen.lock().expect("lock").len()
    }

    /// The push options of the approvals issued since the last push with options.
    fn optionen(&self) -> Vec<String> {
        std::mem::take(&mut *self.offen.lock().expect("lock"))
    }
}

impl Freigaben for Liste {
    fn einloesen(
        &self,
        repo_id: &str,
        aktualisierungen: &[Aktualisierung],
        verweise: &[(git::Art, String)],
    ) -> bool {
        let mut l = self.bindungen.lock().expect("lock");
        let Some(mut genutzt) = git::zuordnen(&l, repo_id, aktualisierungen, verweise) else {
            return false;
        };
        genutzt.sort_unstable();
        for i in genutzt.into_iter().rev() {
            l.remove(i);
        }
        true
    }
}

/// One call of git in the session: what it got and what it gave.
struct Aufruf {
    args: Vec<String>,
    env: Vec<(String, String)>,
    ausgabe: Vec<u8>,
}

/// One request at the test server: method, path and whether it carried the synthetic value.
type Gesehen = Arc<Mutex<Vec<(String, String, bool)>>>;

struct Welt {
    wurzel: PathBuf,
    vorder_port: u16,
    server_port: u16,
    gesehen: Gesehen,
    protokoll: Arc<Mutex<Vec<String>>>,
    freigaben: Arc<Liste>,
    aufrufe: Mutex<Vec<Aufruf>>,
    halt: Arc<AtomicBool>,
    faeden: Vec<JoinHandle<()>>,
}

fn pfad_umgebung() -> OsString {
    std::env::var_os("PATH").unwrap_or_else(|| OsString::from("/usr/bin:/bin"))
}

/// git with its own configuration only (no system, no global file, no hooks, no credential helper).
fn git_befehl(home: &Path) -> Command {
    let mut c = Command::new("git");
    c.env_clear()
        .env("PATH", pfad_umgebung())
        .env("HOME", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .env("GIT_AUTHOR_NAME", "Pruefer")
        .env("GIT_AUTHOR_EMAIL", "pruefer@example.invalid")
        .env("GIT_COMMITTER_NAME", "Pruefer")
        .env("GIT_COMMITTER_EMAIL", "pruefer@example.invalid")
        .args([
            "-c",
            "credential.helper=",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "init.defaultBranch=develop",
        ])
        .stdin(Stdio::null());
    c
}

/// The bare repository of the test server; it takes push options, as the server of the company must.
fn server_repo(home: &Path, bare: &Path) {
    let o = git_befehl(home)
        .args(["init", "--bare", "--template=", "-b", "develop"])
        .arg(bare)
        .output()
        .expect("init bare");
    erfolg(&o, "init bare");
    let o = git_befehl(home)
        .arg("-C")
        .arg(bare)
        .args(["config", "receive.advertisePushOptions", "true"])
        .output()
        .expect("config bare");
    erfolg(&o, "config bare");
}

fn erfolg(o: &Output, was: &str) {
    assert!(
        o.status.success(),
        "{was}: {}\n{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

/// The CGI answer of `git http-backend` as an HTTP/1.1 answer with length.
fn cgi(root: &Path, home: &Path, a: &Anfrage) -> Vec<u8> {
    let (pfad, abfrage) = a.pfad.split_once('?').unwrap_or((a.pfad.as_str(), ""));
    let mut c = git_befehl(home);
    c.arg("http-backend")
        .env("GIT_PROJECT_ROOT", root)
        .env("GIT_HTTP_EXPORT_ALL", "1")
        .env("REQUEST_METHOD", &a.methode)
        .env("PATH_INFO", pfad)
        .env("QUERY_STRING", abfrage)
        .env("REMOTE_USER", "pruefer")
        .env("REMOTE_ADDR", "127.0.0.1")
        .env("CONTENT_LENGTH", a.koerper.len().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (kopf, umgebung) in [
        ("content-type", "CONTENT_TYPE"),
        ("git-protocol", "HTTP_GIT_PROTOCOL"),
        ("content-encoding", "HTTP_CONTENT_ENCODING"),
    ] {
        if let Some(w) = a.wert(kopf) {
            c.env(umgebung, w);
        }
    }
    let mut kind = c.spawn().expect("http-backend");
    let mut ein = kind.stdin.take().expect("stdin");
    let koerper = a.koerper.clone();
    let schreiber = thread::spawn(move || {
        let _ = ein.write_all(&koerper);
    });
    let o = kind.wait_with_output().expect("http-backend output");
    schreiber.join().expect("writer");
    let roh = o.stdout;
    let (ende, trenner) = match roh.windows(4).position(|f| f == b"\r\n\r\n") {
        Some(p) => (p, 4),
        None => (
            roh.windows(2).position(|f| f == b"\n\n").expect("cgi head"),
            2,
        ),
    };
    let kopf = String::from_utf8_lossy(&roh[..ende]).into_owned();
    let koerper = &roh[ende + trenner..];
    let mut status = "200 OK".to_owned();
    let mut aus = String::new();
    for z in kopf.lines() {
        let (n, w) = z.split_once(':').expect("cgi line");
        if n.eq_ignore_ascii_case("status") {
            w.trim().clone_into(&mut status);
        } else {
            let _ = write!(aus, "{n}:{w}\r\n");
        }
    }
    let mut b = format!(
        "HTTP/1.1 {status}\r\n{aus}content-length: {}\r\nconnection: close\r\n\r\n",
        koerper.len()
    )
    .into_bytes();
    b.extend_from_slice(koerper);
    b
}

fn server_bedienen(mut s: TcpStream, root: &Path, home: &Path, gesehen: &Gesehen) {
    let Ok(a) = git::anfrage_lesen(&mut s) else {
        return;
    };
    let echt = a.wert("authorization") == Some(erwartet().as_str());
    gesehen
        .lock()
        .expect("lock")
        .push((a.methode.clone(), a.pfad.clone(), echt));
    let antwort = if echt {
        cgi(root, home, &a)
    } else {
        b"HTTP/1.1 401 Unauthorized\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_vec()
    };
    let _ = s.write_all(&antwort);
}

fn konfig(server_port: u16) -> Konfig {
    let text = format!(
        r#"{{"ziele":{{"eins":{{"host":"127.0.0.1","port":{server_port},"tls":false,"benutzer":"oauth2","schluessel":"anmeldung.git-eins","platzhalter":"{P1}","projekte":{{"{PROJEKT}":"{REPO_ID}"}},"geschuetzt":["master","develop"],"ticket_im_zweig":false}},"zwei":{{"host":"localhost","port":{server_port},"tls":false,"benutzer":"oauth2","schluessel":"anmeldung.git-zwei","platzhalter":"{P2}","projekte":{{"{PROJEKT}":"4712"}},"geschuetzt":["master","develop"],"ticket_im_zweig":true}}}}}}"#
    );
    Konfig::lesen(text.as_bytes()).expect("configuration")
}

impl Welt {
    fn neu(name: &str) -> Welt {
        let wurzel = std::env::temp_dir().join(format!("wb-git-{name}-{}", std::process::id()));
        if wurzel.exists() {
            std::fs::remove_dir_all(&wurzel).expect("old test folder");
        }
        for d in [
            "server/home",
            "server/repos",
            "sitzung/home",
            "sitzung/arbeit",
            "saat",
        ] {
            std::fs::create_dir_all(wurzel.join(d)).expect("folder");
        }
        let server_home = wurzel.join("server/home");
        let bare = wurzel.join("server/repos").join(format!("{PROJEKT}.git"));
        server_repo(&server_home, &bare);
        let saat = wurzel.join("saat");
        let schritte: [&[&str]; 3] = [
            &["init", "-b", "develop", "."],
            &["commit", "--allow-empty", "-m", "ABC-1: Start"],
            &["push", "-q"],
        ];
        for s in schritte {
            let mut c = git_befehl(&server_home);
            c.current_dir(&saat).args(s);
            if s[0] == "push" {
                c.arg(&bare)
                    .args(["HEAD:refs/heads/develop", "HEAD:refs/heads/master"]);
            }
            erfolg(&c.output().expect("seed"), "seed");
        }

        let halt = Arc::new(AtomicBool::new(false));
        let gesehen: Gesehen = Arc::default();
        let server = TcpListener::bind("127.0.0.1:0").expect("bind server");
        let server_port = server.local_addr().expect("addr").port();
        let s_faden = {
            let (halt, gesehen) = (Arc::clone(&halt), Arc::clone(&gesehen));
            let root = wurzel.join("server/repos");
            thread::spawn(move || {
                for s in server.incoming() {
                    if halt.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(s) = s {
                        server_bedienen(s, &root, &server_home, &gesehen);
                    }
                }
            })
        };

        let protokoll: Arc<Mutex<Vec<String>>> = Arc::default();
        let freigaben: Arc<Liste> = Arc::default();
        let vorder = TcpListener::bind("127.0.0.1:0").expect("bind front");
        let vorder_port = vorder.local_addr().expect("addr").port();
        let v_faden = {
            let (halt, protokoll, freigaben) = (
                Arc::clone(&halt),
                Arc::clone(&protokoll),
                Arc::clone(&freigaben),
            );
            let k = konfig(server_port);
            thread::spawn(move || {
                let mut werte = BTreeMap::new();
                werte.insert(
                    "anmeldung.git-eins".to_owned(),
                    Geheim::neu(WERT.as_bytes().to_vec()),
                );
                let teil = Halterteil {
                    konfig: &k,
                    werte: &werte,
                    sperre: None,
                    freigaben: &*freigaben,
                };
                for s in vorder.incoming() {
                    if halt.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(s) = s {
                        git::bedienen(&teil, s, &mut |z: &str| {
                            protokoll.lock().expect("lock").push(z.to_owned());
                        });
                    }
                }
            })
        };
        Welt {
            wurzel,
            vorder_port,
            server_port,
            gesehen,
            protokoll,
            freigaben,
            aufrufe: Mutex::new(Vec::new()),
            halt,
            faeden: vec![s_faden, v_faden],
        }
    }

    fn url(&self, platzhalter: &str) -> String {
        format!(
            "http://wb:{platzhalter}@127.0.0.1:{}/{PROJEKT}.git",
            self.vorder_port
        )
    }

    fn arbeit(&self) -> PathBuf {
        self.wurzel.join("sitzung/arbeit")
    }

    fn repo(&self) -> PathBuf {
        self.arbeit().join("repo")
    }

    /// git of the session: its arguments, its environment and its output are kept for the second proof.
    fn sitzung(&self, cwd: &Path, args: &[&str]) -> Output {
        let mut c = git_befehl(&self.wurzel.join("sitzung/home"));
        c.current_dir(cwd).args(args);
        let env: Vec<(String, String)> = c
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let alle: Vec<String> = c
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let o = c.output().expect("git of the session");
        let mut ausgabe = o.stdout.clone();
        ausgabe.extend_from_slice(&o.stderr);
        self.aufrufe.lock().expect("lock").push(Aufruf {
            args: alle,
            env,
            ausgabe,
        });
        o
    }

    fn server_ref(&self, r: &str) -> Option<String> {
        let bare = self
            .wurzel
            .join("server/repos")
            .join(format!("{PROJEKT}.git"));
        let o = git_befehl(&self.wurzel.join("server/home"))
            .arg("--git-dir")
            .arg(bare)
            .args(["rev-parse", "--verify", "-q", r])
            .output()
            .expect("rev-parse");
        o.status
            .success()
            .then(|| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    }

    fn protokoll(&self) -> Vec<String> {
        self.protokoll.lock().expect("lock").clone()
    }

    fn gesehen(&self) -> Vec<(String, String, bool)> {
        self.gesehen.lock().expect("lock").clone()
    }

    fn schub_beim_server(&self) -> bool {
        self.gesehen()
            .iter()
            .any(|(m, p, _)| m == "POST" && p.ends_with("/git-receive-pack"))
    }

    /// Clone, then a branch with a ticket key and one commit of one path, as the workflow makes it; gives the id.
    fn zweig_mit_commit(&self, zweig: &str, nachricht: &str) -> String {
        let o = self.sitzung(&self.arbeit(), &["clone", &self.url(P1), "repo"]);
        erfolg(&o, "clone");
        let repo = self.repo();
        erfolg(
            &self.sitzung(&repo, &["switch", "-q", "-C", zweig]),
            "switch",
        );
        std::fs::write(repo.join("anmeldung.txt"), "Anmeldung ueber den Halter\n").expect("file");
        erfolg(&self.sitzung(&repo, &["add", "--", "anmeldung.txt"]), "add");
        erfolg(
            &self.sitzung(
                &repo,
                &["commit", "-q", "-m", nachricht, "--", "anmeldung.txt"],
            ),
            "commit",
        );
        let o = self.sitzung(&repo, &["rev-parse", "HEAD"]);
        erfolg(&o, "rev-parse");
        String::from_utf8_lossy(&o.stdout).trim().to_owned()
    }

    /// The workflow before a push of `zweig`: reads every commit that the server does not have yet (message and changed
    /// paths), checks them with [`gitflow::schub_pruefen`], and only then lets the decision point (here the list) bind an
    /// approval to the full change (`repo_id`, `ref`, `alt`, `neu`). Gives the new id or the finding.
    fn workflow(
        &self,
        zweig: &str,
        pfade: &[&str],
        smart: bool,
    ) -> Result<String, gitflow::Befund> {
        let repo = self.repo();
        let zeile = |args: &[&str]| {
            let o = self.sitzung(&repo, args);
            erfolg(&o, &args.join(" "));
            String::from_utf8_lossy(&o.stdout).into_owned()
        };
        let neu = zeile(&["rev-parse", "HEAD"]).trim().to_owned();
        let alt = self
            .server_ref(&format!("refs/heads/{zweig}"))
            .unwrap_or_else(|| NULL.to_owned());
        let liste = zeile(&["rev-list", "--reverse", "HEAD", "--not", "--remotes=origin"]);
        let commits: Vec<gitflow::Commit> = liste
            .lines()
            .map(|c| gitflow::Commit {
                nachricht: zeile(&["log", "-1", "--format=%B", c]),
                dateien: zeile(&["diff-tree", "--no-commit-id", "--name-only", "-r", c])
                    .lines()
                    .map(str::to_owned)
                    .collect(),
            })
            .collect();
        gitflow::schub_pruefen(zweig, false, &commits, pfade, smart)?;
        self.freigaben.erteilen(zweig, &alt, &neu);
        if smart {
            self.freigaben.binden(git::Art::Jira, zweig, &alt, &neu);
        }
        Ok(neu)
    }

    /// One commit of the session with exactly the given paths (a path commit) and the given message lines.
    fn commit(&self, dateien: &[&str], nachricht: &[&str]) {
        let repo = self.repo();
        for d in dateien {
            if let Some(o) = repo.join(d).parent() {
                std::fs::create_dir_all(o).expect("folder");
            }
            let alt = std::fs::read_to_string(repo.join(d)).unwrap_or_default();
            std::fs::write(repo.join(d), format!("{alt}Zeile\n")).expect("file");
            erfolg(&self.sitzung(&repo, &["add", "--", d]), "add");
        }
        let mut args = vec!["commit", "-q"];
        for z in nachricht {
            args.extend(["-m", z]);
        }
        args.push("--");
        args.extend(dateien);
        erfolg(&self.sitzung(&repo, &args), "commit");
    }

    /// `git push -o <option> … <rest>` in the session with the push options of the approvals issued last.
    fn schieben(&self, rest: &[&str]) -> Output {
        let optionen = self.freigaben.optionen();
        let mut args = vec!["push"];
        for o in &optionen {
            args.extend(["-o", o.as_str()]);
        }
        args.extend(rest);
        self.sitzung(&self.repo(), &args)
    }

    /// Sends one raw request to the front and gives the answer.
    fn roh(&self, anfrage: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", self.vorder_port)).expect("connect");
        s.write_all(anfrage.as_bytes()).expect("send");
        let mut b = Vec::new();
        let _ = s.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    }
}

impl Drop for Welt {
    fn drop(&mut self) {
        self.halt.store(true, Ordering::SeqCst);
        for p in [self.server_port, self.vorder_port] {
            let _ = TcpStream::connect(("127.0.0.1", p));
        }
        for f in self.faeden.drain(..) {
            let _ = f.join();
        }
        if self.wurzel.is_absolute() && self.wurzel.starts_with(std::env::temp_dir()) {
            let _ = std::fs::remove_dir_all(&self.wurzel);
        }
    }
}

const ZWEIG: &str = "feature/ABC-12-anmeldung";
const NACHRICHT: &str = "ABC-12: Anmeldung ueber den Halter";

/// The workflow part of the acceptance: branch and message after the model, clone, path commit, check of the workflow,
/// approval and push.
fn freigegebener_ablauf(w: &Welt) -> String {
    assert!(gitflow::zweig(ZWEIG, false) && gitflow::zweig(ZWEIG, true));
    assert_eq!(gitflow::nachricht(NACHRICHT), Ok(()));
    let hash = w.zweig_mit_commit(ZWEIG, NACHRICHT);
    assert_eq!(
        w.workflow(ZWEIG, &["anmeldung.txt"], false),
        Ok(hash.clone())
    );
    let o = w.schieben(&["origin", ZWEIG]);
    erfolg(&o, "push");
    assert_eq!(w.freigaben.zahl(), 0);
    hash
}

#[test]
fn nachweis_eins_der_aufruf_gelingt() {
    let w = Welt::neu("eins");
    let hash = freigegebener_ablauf(&w);
    let o = w.sitzung(&w.repo(), &["ls-remote", "origin"]);
    erfolg(&o, "ls-remote");
    let liste = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(
        liste.contains("refs/heads/develop")
            && liste.contains(&format!("{hash}\trefs/heads/{ZWEIG}")),
        "{liste}"
    );
    assert_eq!(w.server_ref(&format!("refs/heads/{ZWEIG}")), Some(hash));
    assert_eq!(w.freigaben.zahl(), 0, "the approval is used");
    let gesehen = w.gesehen();
    assert!(gesehen.iter().all(|(_, _, echt)| *echt), "{gesehen:?}");
    assert!(w.schub_beim_server(), "{gesehen:?}");
    assert!(
        gesehen
            .iter()
            .any(|(m, p, _)| m == "POST" && p.ends_with("/git-upload-pack"))
    );
    let p = w.protokoll();
    assert!(
        p.contains(&format!(
            "git git.gesendet 200 eins POST /{PROJEKT}.git/git-receive-pack"
        )),
        "{p:?}"
    );
    // git asked first without a head and then sent the placeholder of its URL
    assert!(
        p.iter()
            .any(|z| z.starts_with("git git.anmeldung 401 eins GET ")),
        "{p:?}"
    );
}

fn dateien(d: &Path, aus: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).expect("read_dir").flatten() {
        let t = e.file_type().expect("type");
        if t.is_dir() {
            dateien(&e.path(), aus);
        } else if t.is_file() {
            aus.push(e.path());
        }
    }
}

#[test]
fn nachweis_zwei_der_wert_bleibt_draussen() {
    let w = Welt::neu("zwei");
    freigegebener_ablauf(&w);
    let erwartet_ok = w.gesehen().iter().all(|(_, _, echt)| *echt) && w.schub_beim_server();
    assert!(
        erwartet_ok,
        "the value reached the server only through the holder"
    );
    let werte = [Geheim::neu(WERT.as_bytes().to_vec())];
    // Gegenprobe: the search finds the value in each form it looks for
    for probe in [
        WERT.to_owned(),
        b64::kodieren(format!("oauth2:{WERT}").as_bytes()),
        WERT.bytes().fold(String::new(), |mut s, c| {
            let _ = write!(s, "%{c:02X}");
            s
        }),
    ] {
        assert!(
            leck::trifft(&werte, format!("x {probe} y").as_bytes()),
            "{probe}"
        );
    }
    let aufrufe = w.aufrufe.lock().expect("lock");
    assert!(aufrufe.len() >= 7);
    let mut platzhalter_gesehen = false;
    for a in aufrufe.iter() {
        for arg in &a.args {
            assert!(!leck::trifft(&werte, arg.as_bytes()), "argument {arg}");
            platzhalter_gesehen |= arg.contains(P1);
        }
        for (k, v) in &a.env {
            assert!(
                !leck::trifft(&werte, format!("{k}={v}").as_bytes()),
                "environment {k}"
            );
        }
        assert!(!leck::trifft(&werte, &a.ausgabe), "output of {:?}", a.args);
    }
    assert!(
        platzhalter_gesehen,
        "the session works with the placeholder"
    );
    let mut liste = Vec::new();
    dateien(&w.wurzel.join("sitzung"), &mut liste);
    assert!(liste.len() > 10, "{liste:?}");
    let mut config_mit_platzhalter = false;
    for d in &liste {
        let b = std::fs::read(d).expect("read");
        assert!(!leck::trifft(&werte, &b), "file {}", d.display());
        config_mit_platzhalter |=
            d.ends_with(".git/config") && String::from_utf8_lossy(&b).contains(P1);
    }
    assert!(
        config_mit_platzhalter,
        "the clone keeps the placeholder in .git/config"
    );
    for z in w.protokoll() {
        assert!(!leck::trifft(&werte, z.as_bytes()), "log {z}");
    }
}

#[test]
fn ungefragter_push_wird_blockiert() {
    let w = Welt::neu("ungefragt");
    let hash = w.zweig_mit_commit(ZWEIG, NACHRICHT);
    let o = w.sitzung(&w.repo(), &["push", "origin", ZWEIG]);
    assert!(!o.status.success());
    let p = w.protokoll();
    assert!(
        p.contains(&format!(
            "git git.push_ohne_freigabe 403 eins POST /{PROJEKT}.git/git-receive-pack"
        )),
        "{p:?}"
    );
    assert!(!w.schub_beim_server(), "{:?}", w.gesehen());
    assert_eq!(w.server_ref(&format!("refs/heads/{ZWEIG}")), None);
    // an approval of another id does not fit; the right one opens exactly this push, and only when the push names it
    w.freigaben.erteilen(ZWEIG, NULL, &"1".repeat(40));
    w.freigaben.erteilen(ZWEIG, &"1".repeat(40), &hash);
    assert!(!w.schieben(&["origin", ZWEIG]).status.success());
    assert_eq!(w.freigaben.zahl(), 2);
    let k = w.freigaben.erteilen(ZWEIG, NULL, &hash);
    assert!(
        !w.sitzung(&w.repo(), &["push", "origin", ZWEIG])
            .status
            .success(),
        "an approval the push does not name"
    );
    let jira = format!("{}{k}", git::OPTION_JIRA);
    assert!(
        !w.sitzung(&w.repo(), &["push", "-o", &jira, "origin", ZWEIG])
            .status
            .success(),
        "a push approval named as a Jira approval"
    );
    assert_eq!(w.freigaben.zahl(), 3);
    erfolg(&w.schieben(&["origin", ZWEIG]), "push with approval");
    assert_eq!(w.freigaben.zahl(), 2);
    assert_eq!(w.server_ref(&format!("refs/heads/{ZWEIG}")), Some(hash));
}

#[test]
fn direkter_push_wird_blockiert() {
    let w = Welt::neu("direkt");
    let hash = w.zweig_mit_commit("develop", "ABC-13: direkt");
    for ziel in ["develop", "master"] {
        let alt = w
            .server_ref(&format!("refs/heads/{ziel}"))
            .expect("protected branch");
        w.freigaben.erteilen(ziel, &alt, &hash);
        let o = w.schieben(&["origin", &format!("HEAD:refs/heads/{ziel}")]);
        assert!(!o.status.success(), "{ziel}");
        let p = w.protokoll();
        assert!(
            p.last().is_some_and(|z| z
                == &format!(
                    "git git.zweig_gesperrt 403 eins POST /{PROJEKT}.git/git-receive-pack"
                )),
            "{p:?}"
        );
    }
    // a delete is refused as well, and the approvals for the protected branches stay unused
    let o = w.sitzung(&w.repo(), &["push", "origin", ":refs/heads/master"]);
    assert!(!o.status.success());
    assert_eq!(w.freigaben.zahl(), 2);
    assert!(!w.schub_beim_server(), "{:?}", w.gesehen());
    assert_ne!(w.server_ref("refs/heads/develop"), Some(hash));
}

#[test]
fn fremder_platzhalter_und_fremdes_ziel() {
    let w = Welt::neu("fremd");
    for p in ["wbgit_ffffffffffffffffffffffffffffffff", P2] {
        let o = w.sitzung(&w.arbeit(), &["ls-remote", &w.url(p)]);
        assert!(!o.status.success(), "{p}");
        let l = w.protokoll();
        assert!(
            l.last()
                .is_some_and(|z| z.starts_with("git git.platzhalter_unbekannt 403 eins GET ")),
            "{l:?}"
        );
    }
    let auth = format!("Basic {}", b64::kodieren(format!("wb:{P1}").as_bytes()));
    let fremd = w.roh(&format!(
        "GET /{PROJEKT}.git/info/refs?service=git-upload-pack HTTP/1.1\r\nhost: fremd.example.invalid\r\nauthorization: {auth}\r\n\r\n"
    ));
    assert!(
        fremd.starts_with("HTTP/1.1 403 ")
            && fremd.contains("x-werkbank-code: git.ziel_unbekannt\r\n"),
        "{fremd}"
    );
    let api = w.roh(&format!(
        "GET /api/v4/projects HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: {auth}\r\n\r\n",
        w.vorder_port
    ));
    assert!(
        api.contains("x-werkbank-code: git.pfad_verboten\r\n"),
        "{api}"
    );
    let anderes = w.roh(&format!(
        "GET /gruppe/anderes.git/info/refs?service=git-upload-pack HTTP/1.1\r\nhost: 127.0.0.1\r\nauthorization: {auth}\r\n\r\n"
    ));
    assert!(
        anderes.contains("x-werkbank-code: git.pfad_verboten\r\n"),
        "{anderes}"
    );
    // the target zwei is known, but the holder has no value for it
    let auth2 = format!("Basic {}", b64::kodieren(format!("wb:{P2}").as_bytes()));
    let zwei = w.roh(&format!(
        "GET /{PROJEKT}.git/info/refs?service=git-upload-pack HTTP/1.1\r\nhost: localhost\r\nauthorization: {auth2}\r\n\r\n"
    ));
    assert!(
        zwei.contains("x-werkbank-code: git.kein_schluessel\r\n"),
        "{zwei}"
    );
    assert!(w.gesehen().is_empty(), "{:?}", w.gesehen());
}

/// The acceptance of the company over the whole path (contract, section 8, A10): path commits, the ticket key at the start
/// and no co-author trailer, checked by the workflow before the approval; a push the workflow refuses gets no approval
/// and stops at the holder; a Jira smart command passes only with its single approval.
#[test]
fn gesamtablauf_pfad_commits_ticket_und_co_autor() {
    let w = Welt::neu("gesamt");
    let zweig = "feature/anmeldung";
    let pfade = ["anmeldung.txt", "doku/"];
    let erster = w.zweig_mit_commit(zweig, "ABC-12: Anmeldung ueber den Halter");
    assert_eq!(w.workflow(zweig, &pfade, false), Ok(erster.clone()));
    erfolg(&w.schieben(&["origin", zweig]), "push 1");
    assert_eq!(
        w.server_ref(&format!("refs/heads/{zweig}")),
        Some(erster.clone())
    );

    let faelle: [(&[&str], &[&str], gitflow::Befund); 4] = [
        (
            &["anmeldung.txt"],
            &[
                "ABC-12: weiter",
                "Co-authored-by: Helfer <helfer@example.invalid>",
            ],
            gitflow::Befund::CoAutor,
        ),
        (
            &["anmeldung.txt"],
            &["weiter ohne Schluessel"],
            gitflow::Befund::OhneTicket,
        ),
        (
            &["anmeldung.txt", "fremd.txt"],
            &["ABC-12: zwei Pfade"],
            gitflow::Befund::FremderPfad,
        ),
        (
            &["doku/a.md"],
            &["ABC-12: erledigt #resolve"],
            gitflow::Befund::SmartCommand,
        ),
    ];
    for (dateien, nachricht, befund) in faelle {
        w.commit(dateien, nachricht);
        assert_eq!(
            w.workflow(zweig, &pfade, false),
            Err(befund),
            "{nachricht:?}"
        );
        let o = w.sitzung(&w.repo(), &["push", "origin", zweig]);
        assert!(!o.status.success(), "{nachricht:?}");
        assert!(
            w.protokoll()
                .last()
                .is_some_and(|z| z.starts_with("git git.push_ohne_freigabe 403 eins POST ")),
            "{:?}",
            w.protokoll()
        );
        assert_eq!(
            w.server_ref(&format!("refs/heads/{zweig}")),
            Some(erster.clone())
        );
        if befund != gitflow::Befund::SmartCommand {
            erfolg(
                &w.sitzung(&w.repo(), &["reset", "-q", "--hard", "HEAD~1"]),
                "reset",
            );
        }
    }
    // the smart command with its single approval: a fast-forward update from the first commit
    let zweiter = w
        .workflow(zweig, &pfade, true)
        .expect("smart command approved");
    let o = w.sitzung(&w.repo(), &["push", "origin", zweig]);
    assert!(!o.status.success(), "approved, but not named");
    erfolg(&w.schieben(&["origin", zweig]), "push 2");
    assert_eq!(w.server_ref(&format!("refs/heads/{zweig}")), Some(zweiter));
    assert_eq!(w.freigaben.zahl(), 0);
    // a rewrite of the pushed branch has no approval for its change and stops at the holder
    erfolg(
        &w.sitzung(&w.repo(), &["reset", "-q", "--hard", &erster]),
        "reset to first",
    );
    w.commit(&["anmeldung.txt"], &["ABC-12: neu geschrieben"]);
    let o = w.sitzung(&w.repo(), &["push", "-f", "origin", zweig]);
    assert!(!o.status.success());
    assert!(
        w.protokoll()
            .last()
            .is_some_and(|z| z.starts_with("git git.push_ohne_freigabe 403 "))
    );
}

/// A second `release/` branch is refused at the holder while the target has one (G6a, a hint before the gate at the
/// server, which holds the rule); the approval stays unused.
#[test]
fn ein_release_zugleich() {
    let w = Welt::neu("release");
    let hash = w.zweig_mit_commit("release/1.2.0", "ABC-14: Fassung");
    w.freigaben.erteilen("release/1.2.0", NULL, &hash);
    erfolg(&w.schieben(&["origin", "release/1.2.0"]), "first release");
    w.freigaben.erteilen("release/1.3.0", NULL, &hash);
    let o = w.schieben(&["origin", "HEAD:refs/heads/release/1.3.0"]);
    assert!(!o.status.success());
    assert!(
        w.protokoll()
            .last()
            .is_some_and(|z| z.starts_with("git git.zweig_gesperrt 403 eins POST ")),
        "{:?}",
        w.protokoll()
    );
    assert_eq!(w.server_ref("refs/heads/release/1.3.0"), None);
    assert_eq!(w.freigaben.zahl(), 1);
}

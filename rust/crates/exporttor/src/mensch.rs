//! The command `push` of a human (contract section 13.6): a commit or tag object from the work tree of an agent goes to a target
//! the human names, from a throwaway repository of the human, never with the configuration, a remote or a rewrite of the agent.
//!
//! Order (fail closed): the call ([`crate::aufruf`]), `hook.json`, the proof of the human (the owner of the new throwaway folder
//! is not the account of the agent), the rights of the hook folder, `core.hooksPath` and the work tree of the repository, the
//! source resolved once to a full hash. Then the throwaway repository fetches the refs of the target, copies the objects of the
//! agent into its own pack (`alternates` only for the copy; `index-pack` computes every hash from the content; `fsck` checks
//! the connection after `alternates` is gone) and pushes exactly that hash. The hook `pre-push` decides as for every push; its
//! line is the answer. Every git call is built by [`crate::hook::git_befehl`], the one place of the fixed environment.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};

use crate::aufruf::PushAufruf;
use crate::ausgabe::Ausgang;
use crate::code::{ALLE_CODES, Code};
use crate::form::hash_gueltig;
use crate::hook::{
    Ebenen, HookDatei, Ort, arbeitsbaum, ausfuehren, git, git_befehl, hookpfad, konto_lesen,
    ordner_pruefen, os, rechte, unter, zeile,
};

/// The name of the remote in the throwaway repository; the hook gets it as its first argument.
const REMOTE: &str = "ziel";

/// Runs the command; the line before the push goes to stderr at once (contract 13.6).
pub(crate) fn push(aufruf: &PushAufruf) -> Ausgang {
    ablauf(aufruf, &mut std::io::stderr()).unwrap_or_else(kurz)
}

/// The steps of 13.6 in their order.
fn ablauf(a: &PushAufruf, vorher: &mut dyn Write) -> Result<Ausgang, Code> {
    let ordner = std::fs::canonicalize(&a.hookordner).map_err(|_| Code::HookFehlt)?;
    let datei = HookDatei::lesen(&ordner)?;
    let wegwerf = Wegwerf::anlegen().ok_or(Code::Intern)?;
    let euid = rechte(&wegwerf.0).map(|(uid, _)| uid);
    let sudo = std::env::var("SUDO_UID").ok();
    if !mensch(euid, datei.konto, sudo.as_deref()) {
        return Err(Code::MenschFehlt);
    }
    let ordner = ordner_pruefen(&ordner, datei.konto)?;
    let gebunden = hookpfad(&a.repo, true).and_then(|p| std::fs::canonicalize(p).ok());
    if gebunden.as_deref() != Some(ordner.as_path()) {
        return Err(Code::HookpfadFalsch);
    }
    let baum = arbeitsbaum(&a.repo, true).ok_or(Code::HookpfadFalsch)?;
    if datei.pfade().any(|p| unter(p, &baum)) {
        return Err(Code::HookordnerSchreibbar);
    }
    let hash = quelle_aufloesen(&a.repo, &a.quelle).ok_or(Code::Eingabe)?;
    let objekte = objektordner(&a.repo).ok_or(Code::Intern)?;
    let repo = wegwerf.0.join("repo");
    anlegen(&wegwerf.0, &repo, &hash, &ordner, &a.url).ok_or(Code::Intern)?;
    let holen = git_befehl(
        Ort::Wegwerf {
            ordner: &repo,
            hookordner: None,
        },
        Ebenen::WieDerPush,
        None,
        &[os("fetch"), os("--no-tags"), os("--quiet"), os(REMOTE)],
    );
    ausfuehren(holen, None).ok_or(Code::PushGescheitert)?;
    kopieren(&repo, &objekte, &hash).ok_or(Code::Intern)?;
    let _ = writeln!(
        vorher,
        "wb-export-tor: push {hash} {} {}",
        a.ziel,
        url_gezeigt(&a.url)
    );
    let (gelungen, fehlertext) =
        pushen(&repo, &ordner, &hash, &a.ziel).ok_or(Code::PushGescheitert)?;
    Ok(antwort(gelungen, &fehlertext))
}

/// The answer of a step before the push, like the start check: `{"entscheidung":"abgelehnt","code":"<code>"}`.
fn kurz(code: Code) -> Ausgang {
    Ausgang {
        rc: code.rc(),
        stdout: format!(
            "{{\"entscheidung\":\"abgelehnt\",\"code\":\"{}\"}}\n",
            code.text()
        ),
        stderr: format!("wb-export-tor: {}\n", code.text()),
    }
}

/// The proof of the human: the effective uid is known and not the account of the agent; uid 0 only when `SUDO_UID` does not
/// name the account either. Without POSIX rights there is no uid, and the command refuses.
fn mensch(euid: Option<u32>, konto: u32, sudo_uid: Option<&str>) -> bool {
    match euid {
        None => false,
        Some(uid) if uid == konto => false,
        Some(0) => sudo_uid.and_then(konto_lesen) != Some(konto),
        Some(_) => true,
    }
}

/// `--quelle` resolved once in the repository: a full hash of a commit or a tag object.
fn quelle_aufloesen(repo: &Path, quelle: &str) -> Option<String> {
    let aus = git(
        Some(repo),
        &[
            os("rev-parse"),
            os("--verify"),
            os("--end-of-options"),
            os(quelle),
        ],
        true,
    )?;
    let hash = zeile(&aus)?;
    if !hash_gueltig(&hash) {
        return None;
    }
    let art = zeile(&git(
        Some(repo),
        &[os("cat-file"), os("-t"), os(&hash)],
        true,
    )?)?;
    matches!(art.as_str(), "commit" | "tag").then_some(hash)
}

/// The object folder of the repository: `objects` in its common git folder, resolved.
fn objektordner(repo: &Path) -> Option<PathBuf> {
    let aus = git(
        Some(repo),
        &[
            os("rev-parse"),
            os("--path-format=absolute"),
            os("--git-common-dir"),
        ],
        true,
    )?;
    let ordner = std::fs::canonicalize(PathBuf::from(zeile(&aus)?).join("objects")).ok()?;
    ordner.is_dir().then_some(ordner)
}

/// The throwaway repository in `repo` below `wegwerf`, with the hash format of the source and only the three settings of 13.6.
fn anlegen(wegwerf: &Path, repo: &Path, hash: &str, hookordner: &Path, url: &str) -> Option<()> {
    let format = if hash.len() == 64 {
        "--object-format=sha256"
    } else {
        "--object-format=sha1"
    };
    let init = git_befehl(
        Ort::Ausserhalb(wegwerf),
        Ebenen::Fest,
        None,
        &[os("init"), os("-q"), os(format), repo.as_os_str()],
    );
    ausfuehren(init, None)?;
    let ort = Ort::Wegwerf {
        ordner: repo,
        hookordner: None,
    };
    let abholen = format!("+refs/heads/*:refs/remotes/{REMOTE}/*");
    for (schluessel, wert) in [
        ("core.hooksPath", hookordner.as_os_str()),
        ("remote.ziel.url", os(url)),
        ("remote.ziel.fetch", os(&abholen)),
    ] {
        let befehl = git_befehl(
            ort,
            Ebenen::Fest,
            None,
            &[os("config"), os(schluessel), wert],
        );
        ausfuehren(befehl, None)?;
    }
    Some(())
}

/// Copies the objects reachable from `hash`, without those of the fetched refs of the target, from the object folder of the
/// agent into a pack of the throwaway repository; then `alternates` is gone and `fsck` checks that `hash` is complete.
fn kopieren(repo: &Path, objekte: &Path, hash: &str) -> Option<()> {
    let ort = Ort::Wegwerf {
        ordner: repo,
        hookordner: None,
    };
    let geholt = ausfuehren(
        git_befehl(
            ort,
            Ebenen::Fest,
            None,
            &[
                os("for-each-ref"),
                os("--format=%(objectname)"),
                os("refs/remotes/ziel/"),
            ],
        ),
        None,
    )?;
    let revs = revisionen(hash, &String::from_utf8(geholt).ok()?);
    let pfad = objekte.as_os_str().as_encoded_bytes();
    if pfad.contains(&b'\n') {
        return None;
    }
    let alternates = repo
        .join(".git")
        .join("objects")
        .join("info")
        .join("alternates");
    std::fs::write(&alternates, [pfad, b"\n"].concat()).ok()?;
    // alternates goes in any case; then the copy must be whole.
    let gepackt = packen(ort, revs.as_bytes());
    std::fs::remove_file(&alternates).ok()?;
    gepackt?;
    let pruefen = git_befehl(
        ort,
        Ebenen::Fest,
        None,
        &[
            os("fsck"),
            os("--connectivity-only"),
            os("--no-dangling"),
            os("--no-progress"),
            os(hash),
        ],
    );
    ausfuehren(pruefen, None).map(|_| ())
}

/// The input of `pack-objects --revs`: the hash, then each fetched ref of the target with `^` (left out).
fn revisionen(hash: &str, geholt: &str) -> String {
    let mut revs = format!("{hash}\n");
    for h in geholt.lines().filter(|h| !h.is_empty()) {
        revs.push('^');
        revs.push_str(h);
        revs.push('\n');
    }
    revs
}

/// `pack-objects --revs --stdout` into `index-pack --stdin`; both must end with 0.
fn packen(ort: Ort<'_>, revs: &[u8]) -> Option<()> {
    let mut pack = git_befehl(
        ort,
        Ebenen::Fest,
        None,
        &[os("pack-objects"), os("--revs"), os("--stdout"), os("-q")],
    )
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .ok()?;
    let strom = pack.stdout.take()?;
    let index = git_befehl(ort, Ebenen::Fest, None, &[os("index-pack"), os("--stdin")])
        .stdin(Stdio::from(strom))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let geschrieben = pack
        .stdin
        .take()
        .is_some_and(|mut ein| ein.write_all(revs).is_ok());
    // Both processes are waited for before any answer, so none is left.
    let pack_ende = pack.wait();
    let index_ende = index.and_then(|mut i| i.wait());
    pack_ende.ok().filter(ExitStatus::success)?;
    index_ende.ok().filter(ExitStatus::success)?;
    geschrieben.then_some(())
}

/// `git push --porcelain ziel <hash>:<ziel>` with the hook of the hook folder; whether it ended with 0, and its stdout and then
/// its stderr. Where git writes the output of the hook `pre-push` depends on its version (stdout or stderr), so both count.
fn pushen(repo: &Path, hookordner: &Path, hash: &str, ziel: &str) -> Option<(bool, String)> {
    let spec = format!("{hash}:{ziel}");
    let aus = git_befehl(
        Ort::Wegwerf {
            ordner: repo,
            hookordner: Some(hookordner),
        },
        Ebenen::WieDerPush,
        None,
        &[os("push"), os("--porcelain"), os(REMOTE), os(&spec)],
    )
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .output()
    .ok()?;
    let text = [aus.stdout.as_slice(), b"\n", aus.stderr.as_slice()].concat();
    Some((
        aus.status.success(),
        String::from_utf8_lossy(&text).into_owned(),
    ))
}

/// The answer after the push (contract 13.6): the line of the hook, its code and rc, or `et.push_gescheitert`; `et.intern`
/// when git pushed without a line of the hook.
fn antwort(gelungen: bool, fehler: &str) -> Ausgang {
    let zeile = fehler
        .lines()
        .rev()
        .find(|z| z.starts_with("{\"entscheidung\":"));
    match (gelungen, zeile) {
        (true, Some(z)) => Ausgang {
            rc: 0,
            stdout: format!("{z}\n"),
            stderr: String::new(),
        },
        (true, None) => kurz(Code::Intern),
        (false, Some(z)) => match hook_code(z) {
            Some(code) => Ausgang {
                rc: code.rc(),
                stdout: format!("{z}\n"),
                stderr: format!("wb-export-tor: {}\n", code.text()),
            },
            None => kurz(Code::PushGescheitert),
        },
        (false, None) => kurz(code_zeile(fehler).unwrap_or(Code::PushGescheitert)),
    }
}

/// The code of a line of the hook; `None` when the line is no JSON, has no code (`null`) or names no known code.
fn hook_code(z: &str) -> Option<Code> {
    let wert = crate::json::lesen(z.as_bytes()).ok()?;
    wert["code"].as_str().and_then(code_von)
}

/// The code of the last line `wb-export-tor: <code>`.
fn code_zeile(fehler: &str) -> Option<Code> {
    fehler
        .lines()
        .rev()
        .find_map(|z| z.strip_prefix("wb-export-tor: "))
        .and_then(code_von)
}

fn code_von(text: &str) -> Option<Code> {
    ALLE_CODES.into_iter().find(|c| c.text() == text)
}

/// The URL as the line before the push shows it: without the part before `@` in the authority (user, password).
fn url_gezeigt(url: &str) -> String {
    let ohne_nutzer = |a: &str| a.rsplit_once('@').map_or(a, |(_, h)| h).to_owned();
    if let Some((schema, rest)) = url.split_once("://") {
        return match rest.split_once('/') {
            Some((autoritaet, pfad)) => format!("{schema}://{}/{pfad}", ohne_nutzer(autoritaet)),
            None => format!("{schema}://{}", ohne_nutzer(rest)),
        };
    }
    match url.split_once(':') {
        Some((vorn, pfad)) => format!("{}:{pfad}", ohne_nutzer(vorn)),
        None => url.to_owned(),
    }
}

/// The throwaway folder of the command: new, mode 0700, in the folder for temporary files of the caller; removed when dropped.
struct Wegwerf(PathBuf);

impl Wegwerf {
    /// A new folder in the folder for temporary files.
    fn anlegen() -> Option<Self> {
        Self::anlegen_in(&std::env::temp_dir()).ok()
    }

    /// A new folder in `basis`; a name that exists already is never taken. Any other error ends at once with that error;
    /// after 100 names that exist, `AlreadyExists`.
    fn anlegen_in(basis: &Path) -> std::io::Result<Self> {
        for n in 0..100_u32 {
            let p = basis.join(format!("wb-export-tor-push-{}-{n}", std::process::id()));
            match ordner_neu(&p) {
                Ok(()) => return Ok(Self(p)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Wegwerf {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Creates the folder `p`, under POSIX with mode 0700. One function with the platform choice inside: cargo-mutants reads the
/// source as text and does not evaluate `cfg`.
fn ordner_neu(p: &Path) -> std::io::Result<()> {
    let bauer = std::fs::DirBuilder::new();
    #[cfg(unix)]
    let bauer = {
        use std::os::unix::fs::DirBuilderExt;
        let mut b = bauer;
        b.mode(0o700);
        b
    };
    bauer.create(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn nachweis_des_menschen() {
        assert!(mensch(Some(501), 1001, None));
        assert!(!mensch(Some(1001), 1001, None));
        assert!(!mensch(None, 1001, None));
        assert!(mensch(Some(0), 1001, None));
        assert!(mensch(Some(0), 1001, Some("501")));
        assert!(!mensch(Some(0), 1001, Some("1001")));
        assert!(mensch(Some(0), 1001, Some("01001")));
        assert!(!mensch(Some(0), 0, None));
        assert!(mensch(Some(1001), 501, Some("501")));
    }

    #[test]
    fn url_ohne_nutzer() {
        let https = concat!("https://nutzer:", "pw", "@h.example/team/x.git");
        assert_eq!(url_gezeigt(https), "https://h.example/team/x.git");
        assert_eq!(
            url_gezeigt("https://h.example/x.git"),
            "https://h.example/x.git"
        );
        assert_eq!(url_gezeigt("https://a@h.example"), "https://h.example");
        let ssh = concat!("ssh://git", "@h.example:22/x.git");
        assert_eq!(url_gezeigt(ssh), "ssh://h.example:22/x.git");
        let kurz = concat!("git", "@h.example:team/x.git");
        assert_eq!(url_gezeigt(kurz), "h.example:team/x.git");
        assert_eq!(url_gezeigt("h.example:x.git"), "h.example:x.git");
        assert_eq!(url_gezeigt("ohne"), "ohne");
    }

    const ERLAUBT: &str = "{\"entscheidung\":\"erlaubt\",\"code\":null,\"grund\":null,\"funde\":[],\"weitere\":0,\"ausgeschlossen\":null,\"uebernommen\":null,\"freigabe\":null}";
    const SPERRE: &str = "{\"entscheidung\":\"abgelehnt\",\"code\":\"et.sperrliste\",\"grund\":\"Eintrag der Sperrliste gefunden\",\"funde\":[],\"weitere\":0,\"ausgeschlossen\":null,\"uebernommen\":null,\"freigabe\":null}";

    fn kurz_text(code: &str) -> String {
        format!("{{\"entscheidung\":\"abgelehnt\",\"code\":\"{code}\"}}\n")
    }

    #[test]
    fn antwort_nach_dem_push() {
        let a = antwort(true, &format!("{ERLAUBT}\nTo h\n"));
        assert_eq!(
            (a.rc, a.stdout, a.stderr),
            (0, format!("{ERLAUBT}\n"), String::new())
        );
        let a = antwort(
            false,
            &format!("{SPERRE}\nwb-export-tor: et.sperrliste\nerror: failed\n"),
        );
        assert_eq!(
            (a.rc, a.stdout, a.stderr),
            (
                1,
                format!("{SPERRE}\n"),
                "wb-export-tor: et.sperrliste\n".to_owned()
            )
        );
        // The hook allowed, the target refused: the push failed.
        let a = antwort(false, &format!("{ERLAUBT}\n ! [remote rejected]\n"));
        assert_eq!(
            (a.rc, a.stdout, a.stderr),
            (
                1,
                kurz_text("et.push_gescheitert"),
                "wb-export-tor: et.push_gescheitert\n".to_owned()
            )
        );
        // No line of the hook: git refused the ref before the hook ran.
        let a = antwort(false, " ! [rejected] (non-fast-forward)\n");
        assert_eq!((a.rc, a.stdout), (1, kurz_text("et.push_gescheitert")));
        // An error of the hook without its line on stdout.
        let a = antwort(false, "wb-export-tor: et.hook_fehlt\n");
        assert_eq!((a.rc, a.stdout), (1, kurz_text("et.hook_fehlt")));
        let a = antwort(false, "wb-export-tor: et.intern\n");
        assert_eq!((a.rc, a.stdout), (70, kurz_text("et.intern")));
        // Pushed without a line of the hook: never rc 0.
        let a = antwort(true, "To h\n");
        assert_eq!((a.rc, a.stdout), (70, kurz_text("et.intern")));
        // A line of the remote is no line of the hook.
        let a = antwort(false, &format!("remote: {ERLAUBT}\n"));
        assert_eq!((a.rc, a.stdout), (1, kurz_text("et.push_gescheitert")));
        let a = antwort(true, &format!("remote: {SPERRE}\n{ERLAUBT}\n"));
        assert_eq!((a.rc, a.stdout), (0, format!("{ERLAUBT}\n")));
        // The last line of the hook counts; an unknown code is a failed push.
        let a = antwort(false, &format!("{ERLAUBT}\n{SPERRE}\n"));
        assert_eq!(a.rc, 1);
        assert_eq!(a.stdout, format!("{SPERRE}\n"));
        let fremd = SPERRE.replace("et.sperrliste", "et.unbekannt");
        let a = antwort(false, &format!("{fremd}\n"));
        assert_eq!(a.stdout, kurz_text("et.push_gescheitert"));
        assert_eq!(hook_code("kein json"), None);
        assert_eq!(hook_code("{\"code\":1}"), None);
        assert_eq!(hook_code("{\"code\":null}"), None);
        assert_eq!(
            hook_code("{\"code\":\"et.sperrliste\"}"),
            Some(Code::Sperrliste)
        );
    }

    #[test]
    fn kurze_antwort() {
        let a = kurz(Code::MenschFehlt);
        assert_eq!(
            (a.rc, a.stdout, a.stderr),
            (
                1,
                kurz_text("et.mensch_fehlt"),
                "wb-export-tor: et.mensch_fehlt\n".to_owned()
            )
        );
        assert_eq!(kurz(Code::Aufruf).rc, 64);
    }

    #[test]
    fn revisionen_ohne_die_des_ziels() {
        let h = "a".repeat(40);
        assert_eq!(revisionen(&h, ""), format!("{h}\n"));
        let b = "b".repeat(40);
        let c = "c".repeat(40);
        assert_eq!(
            revisionen(&h, &format!("{b}\n{c}\n")),
            format!("{h}\n^{b}\n^{c}\n")
        );
    }

    #[test]
    fn wegwerf_neu_nur_fuer_den_besitzer_und_danach_weg() {
        let w = Wegwerf::anlegen().expect("folder");
        let pfad = w.0.clone();
        assert!(pfad.is_dir());
        assert!(pfad.starts_with(std::env::temp_dir()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modus = std::fs::metadata(&pfad).expect("meta").permissions().mode();
            assert_eq!(modus & 0o777, 0o700);
        }
        let zweiter = Wegwerf::anlegen().expect("second folder");
        assert_ne!(zweiter.0, pfad);
        assert!(
            ordner_neu(&pfad).is_err(),
            "an existing name is never taken"
        );
        std::fs::write(pfad.join("datei"), b"x").expect("file");
        drop(w);
        assert!(!pfad.exists());
        drop(zweiter);
        // Another error than an existing name ends at once with that error.
        let fehlt =
            std::env::temp_dir().join(format!("wb-export-tor-fehlt-{}", std::process::id()));
        let e = Wegwerf::anlegen_in(&fehlt).err().expect("no folder");
        assert_eq!(e.kind(), ErrorKind::NotFound);
    }

    /// git in `ordner` with a fixed identity for commits; stdout when it ends with 0.
    fn test_git(ordner: &Path, args: &[&str]) -> String {
        let mail = format!("{}@{}", "test", "example.invalid");
        let aus = std::process::Command::new("git")
            .current_dir(ordner)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", &mail)
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", &mail)
            .stdin(Stdio::null())
            .output()
            .expect("git starts");
        assert!(aus.status.success(), "git {args:?}");
        String::from_utf8(aus.stdout)
            .expect("utf-8")
            .trim_end()
            .to_owned()
    }

    #[test]
    fn kopieren_nur_ganz_und_ohne_alternates() {
        let w = Wegwerf::anlegen().expect("folder");
        let (quelle, ziel) = (w.0.join("quelle"), w.0.join("ziel"));
        for r in [&quelle, &ziel] {
            test_git(&w.0, &["init", "-q", r.to_str().expect("path")]);
        }
        let baum = test_git(&quelle, &["hash-object", "-t", "tree", "-w", "--stdin"]);
        let commit = test_git(&quelle, &["commit-tree", &baum, "-m", "x"]);
        let objekte = quelle.join(".git").join("objects");
        let alternates = ziel.join(".git/objects/info/alternates");
        // The commit is copied; alternates is gone and the object stands in the throwaway repository itself.
        assert_eq!(kopieren(&ziel, &objekte, &commit), Some(()));
        assert!(!alternates.exists());
        test_git(&ziel, &["cat-file", "-e", &commit]);
        // An object the agent does not have: no copy, and alternates is gone all the same.
        let fremd = "1".repeat(commit.len());
        assert_eq!(kopieren(&ziel, &objekte, &fremd), None);
        assert!(!alternates.exists());
        // packen alone: a known object passes, an unknown one fails.
        let ort = Ort::Wegwerf {
            ordner: &ziel,
            hookordner: None,
        };
        assert_eq!(packen(ort, format!("{commit}\n").as_bytes()), Some(()));
        assert_eq!(packen(ort, format!("{fremd}\n").as_bytes()), None);
    }

    #[test]
    fn git_im_wegwerf_repo() {
        let ordner = Path::new("/wegwerf/repo");
        let hooks = Path::new("/produkt/hooks");
        let mit_hook = git_befehl(
            Ort::Wegwerf {
                ordner,
                hookordner: Some(hooks),
            },
            Ebenen::WieDerPush,
            None,
            &[os("push")],
        );
        let args: Vec<String> = mit_hook
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let fest = [
            "--no-replace-objects",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "protocol.ext.allow=never",
            "-c",
            "core.sshCommand=ssh",
            "-c",
            "core.gitProxy=",
        ];
        let mut soll: Vec<String> = fest.iter().map(|s| (*s).to_owned()).collect();
        soll.extend([
            "-c".to_owned(),
            "core.hooksPath=/produkt/hooks".to_owned(),
            "push".to_owned(),
        ]);
        assert_eq!(args, soll);
        let ohne = git_befehl(
            Ort::Wegwerf {
                ordner,
                hookordner: None,
            },
            Ebenen::Fest,
            None,
            &[os("fetch")],
        );
        let ohne_args: Vec<&OsStr> = ohne.get_args().collect();
        assert_eq!(ohne_args.len(), fest.len() + 1);
        assert_eq!(ohne.get_current_dir(), Some(ordner));
        let variablen: Vec<(String, Option<String>)> = ohne
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert!(
            variablen.contains(&("GIT_CONFIG_GLOBAL".to_owned(), Some("/dev/null".to_owned())))
        );
        let mit_nutzer = git_befehl(
            Ort::Wegwerf {
                ordner,
                hookordner: Some(hooks),
            },
            Ebenen::WieDerPush,
            None,
            &[],
        );
        assert!(!mit_nutzer.get_envs().any(|(k, _)| k == "GIT_CONFIG_GLOBAL"));
        assert!(
            mit_nutzer
                .get_envs()
                .any(|(k, v)| k == "GIT_ALLOW_PROTOCOL" && v.is_some())
        );
    }
}

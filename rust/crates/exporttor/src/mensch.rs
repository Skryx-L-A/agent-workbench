//! The command `push` of a human (contract section 13.6): a commit or tag object from the work tree of an agent goes to a target
//! the human names, from a throwaway repository of the human, never with the configuration, a remote or a rewrite of the agent.
//!
//! Order (fail closed): the call ([`crate::aufruf`]), `hook.json`, the proof of the human (the owner of the new throwaway folder
//! is not the account of the agent), the rights of the hook folder, no repository with objects elsewhere (`alternates`, the one
//! of an agent), `core.hooksPath` and the work tree of the repository, the source resolved once to a full hash and not below
//! `refs/agenten/`. Then the throwaway repository fetches the refs of the target, copies the objects of the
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
    Ebenen, HookDatei, Konto, Ort, arbeitsbaum, ausfuehren, git, git_befehl, hookpfad,
    ordner_pruefen, os, rechte, unter, vom_agenten, wer_im_hook, zeile,
};
use crate::repopruefung::{self, Fehler, Wessen};

/// The name of the remote in the throwaway repository; the hook gets it as its first argument.
const REMOTE: &str = "ziel";

/// The second line on stderr for a repository whose objects lie elsewhere (contract 13.6).
const GRUND_ALTERNATES: &str = "--repo leiht Objekte ueber objects/info/alternates (Repo eines Agenten); aus dem eigenen Repo mit git push pushen";

/// Runs the command; the line before the push goes to stderr at once (contract 13.6).
pub(crate) fn push(aufruf: &PushAufruf) -> Ausgang {
    ablauf(aufruf, &mut std::io::stderr()).unwrap_or_else(|f| f.an(kurz(f.code)))
}

/// The steps of 13.6 in their order.
fn ablauf(a: &PushAufruf, vorher: &mut dyn Write) -> Result<Ausgang, Fehler> {
    crate::hook::vertrautes_git().ok_or(Code::Intern)?;
    crate::hook::hookleer_pruefen()?;
    let ordner = std::fs::canonicalize(&a.hookordner).map_err(|_| Code::HookFehlt)?;
    let datei = HookDatei::lesen(&ordner)?;
    let wegwerf = Wegwerf::anlegen().ok_or(Code::Intern)?;
    let euid = rechte(&wegwerf.0).map(|(uid, _)| uid);
    if !mensch_konto(euid, &datei.konto) {
        return Err(Code::MenschFehlt.into());
    }
    let wer = wer_im_hook(&datei.konto, &a.repo);
    let ordner = ordner_pruefen(&ordner, &wer)?;
    if leiht_objekte(&a.repo) {
        let mut aus = Ausgang::aufruf();
        aus.stderr.push_str(GRUND_ALTERNATES);
        aus.stderr.push('\n');
        return Ok(aus);
    }
    crate::hook::git_waehlen(&datei, &wer)?;
    repopruefung::pruefen(&a.repo, &ordner, Some(&wer))?;
    let agent = Wessen::Agent {
        ausserhalb: &ordner,
        streng: Some(&wer),
    };
    let gebunden = hookpfad(&a.repo, agent).and_then(|p| std::fs::canonicalize(p).ok());
    if gebunden.as_deref() != Some(ordner.as_path()) {
        return Err(Code::HookpfadFalsch.into());
    }
    let baum = arbeitsbaum(&a.repo, agent).ok_or(Code::HookpfadFalsch)?;
    if datei.pfade().any(|p| unter(p, &baum)) {
        return Err(Code::HookordnerSchreibbar.into());
    }
    let hash = quelle_aufloesen(&a.repo, &a.quelle, agent).ok_or(Code::Eingabe)?;
    // The command pushes a hash from another repository, so the hook there cannot see whose work it is.
    if vom_agenten(Some(&a.repo), &a.quelle, &hash, agent) {
        return Err(Code::AgentenRef.into());
    }
    let objekte = objektordner(&a.repo, agent).ok_or(Code::Intern)?;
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
    )
    .ok_or(Code::Intern)?;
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
pub(crate) fn kurz(code: Code) -> Ausgang {
    Ausgang {
        rc: code.rc(),
        stdout: format!(
            "{{\"entscheidung\":\"abgelehnt\",\"code\":\"{}\"}}\n",
            code.text()
        ),
        stderr: format!("wb-export-tor: {}\n", code.text()),
    }
}

/// The proof of the human: the effective uid is known, not the account of the agent and not 0. The agent in an enclosure with
/// `--uid 0` has uid 0, and no variable of the environment can tell a human with `sudo` from it (principle 8). Without POSIX
/// rights there is no uid, and the command refuses.
#[cfg_attr(
    windows,
    allow(dead_code, reason = "Windows has no uid; `mensch_konto` refuses there")
)]
fn mensch(euid: Option<u32>, konto: u32) -> bool {
    euid.is_some_and(|uid| uid != 0 && uid != konto)
}

/// [`mensch`] for the account of the platform. Under Windows there is no uid, and the command always refuses (contract 13.6, fail
/// closed, as before). One function with the platform choice inside: cargo-mutants reads the source as text.
#[cfg_attr(
    not(windows),
    allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "a uid under POSIX, a SID under Windows: one signature for both"
    )
)]
fn mensch_konto(euid: Option<u32>, konto: &Konto) -> bool {
    #[cfg(not(windows))]
    {
        mensch(euid, *konto)
    }
    #[cfg(windows)]
    {
        let _ = (euid, konto);
        false
    }
}

/// `--quelle` resolved once in the repository: a full hash of a commit or a tag object.
fn quelle_aufloesen(repo: &Path, quelle: &str, agent: Wessen<'_>) -> Option<String> {
    let aus = git(
        Some(repo),
        &[
            os("rev-parse"),
            os("--verify"),
            os("--end-of-options"),
            os(quelle),
        ],
        agent,
    )?;
    let hash = zeile(&aus)?;
    if !hash_gueltig(&hash) {
        return None;
    }
    let art = zeile(&git(
        Some(repo),
        &[os("cat-file"), os("-t"), os(&hash)],
        agent,
    )?)?;
    matches!(art.as_str(), "commit" | "tag").then_some(hash)
}

/// Whether the common git folder of the repository names other object folders (`objects/info/alternates`, `http-alternates`):
/// the repository of an agent does, and whoever writes that file chooses what `pack-objects` reads. Everything but a missing
/// entry counts. The folder is read without git, because this step stands before the check of the repository. `false` without a
/// repository: the next step refuses that.
fn leiht_objekte(repo: &Path) -> bool {
    repopruefung::git_ordner(repo).is_some_and(|o| {
        let info = o.gemeinsam.join("objects").join("info");
        ["alternates", "http-alternates"].iter().any(|n| {
            !std::fs::symlink_metadata(info.join(n)).is_err_and(|e| e.kind() == ErrorKind::NotFound)
        })
    })
}

/// The object folder of the repository: `objects` in its common git folder, resolved.
fn objektordner(repo: &Path, agent: Wessen<'_>) -> Option<PathBuf> {
    let aus = git(
        Some(repo),
        &[
            os("rev-parse"),
            os("--path-format=absolute"),
            os("--git-common-dir"),
        ],
        agent,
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
    )?;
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
        )?;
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
        )?,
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
    )?;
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
    let mut index = git_befehl(ort, Ebenen::Fest, None, &[os("index-pack"), os("--stdin")])?;
    let mut pack = git_befehl(
        ort,
        Ebenen::Fest,
        None,
        &[os("pack-objects"), os("--revs"), os("--stdout"), os("-q")],
    )?
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .ok()?;
    let strom = pack.stdout.take()?;
    index
        .stdin(Stdio::from(strom))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let gestartet = index.spawn();
    // The command holds the read end of the pipe; while it lives, `pack-objects` never sees the end of `index-pack`.
    drop(index);
    let geschrieben = pack
        .stdin
        .take()
        .is_some_and(|mut ein| ein.write_all(revs).is_ok());
    // Both processes are waited for before any answer, so none is left.
    let pack_ende = pack.wait();
    let index_ende = gestartet.and_then(|mut i| i.wait());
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
    )?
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
pub(crate) struct Wegwerf(pub(crate) PathBuf);

impl Wegwerf {
    /// A new folder in the folder for temporary files.
    pub(crate) fn anlegen() -> Option<Self> {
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
    // only the test with a real git outside Windows uses them
    #[cfg(not(windows))]
    use crate::hook::{befehl_bauen, netz_vorne};
    #[cfg(not(windows))]
    use std::ffi::OsStr;

    #[test]
    fn nachweis_des_menschen() {
        assert!(mensch(Some(501), 1001));
        assert!(!mensch(Some(1001), 1001));
        assert!(!mensch(None, 1001));
        // uid 0 is never a proof: the agent in an enclosure with `--uid 0` has it, and the variable of sudo is not read.
        assert!(!mensch(Some(0), 1001));
        assert!(!mensch(Some(0), 0));
        assert!(mensch(Some(1001), 501));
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

    /// The repository of an agent borrows its objects, a plain one and its linked work tree do not (contract 13.6, M135).
    #[test]
    fn repo_mit_geliehenen_objekten() {
        let w = Wegwerf::anlegen().expect("folder");
        let (person, baum, agent) = (w.0.join("person"), w.0.join("baum"), w.0.join("agent"));
        let pfad = |p: &Path| p.to_str().expect("path").to_owned();
        test_git(&w.0, &["init", "-q", &pfad(&person)]);
        test_git(&person, &["commit", "-q", "--allow-empty", "-m", "x"]);
        test_git(&person, &["worktree", "add", "-q", "-b", "w", &pfad(&baum)]);
        test_git(
            &w.0,
            &["clone", "-q", "--shared", &pfad(&person), &pfad(&agent)],
        );
        assert!(!leiht_objekte(&person));
        assert!(!leiht_objekte(&baum));
        assert!(leiht_objekte(&agent));
        assert!(!leiht_objekte(&w.0.join("fehlt")));
        // Any entry counts: an empty file, a folder, and the list for http.
        let info = person.join(".git/objects/info");
        std::fs::create_dir_all(&info).expect("folder");
        for n in ["alternates", "http-alternates"] {
            std::fs::write(info.join(n), "").expect("file");
            assert!(leiht_objekte(&person), "{n}");
            assert!(leiht_objekte(&baum), "{n}");
            std::fs::remove_file(info.join(n)).expect("remove");
            std::fs::create_dir(info.join(n)).expect("folder");
            assert!(leiht_objekte(&person), "{n}");
            std::fs::remove_dir(info.join(n)).expect("remove");
        }
        assert!(!leiht_objekte(&person));
    }

    /// The source of the command below `refs/agenten/`, under every name (contract 13.6, M134).
    #[test]
    fn quelle_unter_refs_agenten() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
        let w = Wegwerf::anlegen().expect("folder");
        let repo = w.0.join("repo");
        test_git(
            &w.0,
            &["init", "-q", "-b", "main", repo.to_str().expect("path")],
        );
        test_git(&repo, &["commit", "-q", "--allow-empty", "-m", "x"]);
        test_git(&repo, &["update-ref", "refs/agenten/x/arbeit", "HEAD"]);
        test_git(
            &repo,
            &["symbolic-ref", "refs/heads/zeiger", "refs/agenten/x/arbeit"],
        );
        let hash = test_git(&repo, &["rev-parse", "HEAD"]);
        let vom = |q: &str| vom_agenten(Some(&repo), q, &hash, Wessen::Hook);
        for q in [
            "refs/agenten/x/arbeit",
            "agenten/x/arbeit",
            "refs/agenten/x/arbeit^0",
            "zeiger",
            "refs/heads/zeiger",
            "gibt-es-nicht",
            hash.as_str(),
        ] {
            assert!(vom(q), "{q}");
        }
        for q in ["main", "HEAD", "refs/heads/main"] {
            assert!(!vom(q), "{q}");
        }
    }

    #[test]
    fn kopieren_nur_ganz_und_ohne_alternates() {
        if !crate::hook::git_erlaubt(None) {
            return;
        }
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

    /// Under Unix: the command ends under Windows before the throwaway repository (`et.mensch_fehlt`), and there the hook folder
    /// of the fixed values is the path below the program git (`jeder_aufruf_fest` in `hook.rs` holds both forms). The calls are
    /// built for a git from 2.55 on, with the switch of every event; the hook of the gate in the hook folder runs all the same.
    #[cfg(not(windows))]
    #[test]
    fn git_im_wegwerf_repo() {
        let ordner = Path::new("/wegwerf/repo");
        let hooks = Path::new("/produkt/hooks");
        let git = Path::new("/usr/bin/git");
        let mit_hook = befehl_bauen(
            git,
            true,
            Ort::Wegwerf {
                ordner,
                hookordner: Some(hooks),
            },
            Ebenen::WieDerPush,
            None,
            &[os("push")],
        )
        .expect("command");
        let args: Vec<String> = mit_hook
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let fest = netz_vorne("core.hooksPath=/dev/null", false, true);
        let mut soll = fest.clone();
        soll.extend([
            "-c".to_owned(),
            "core.hooksPath=/produkt/hooks".to_owned(),
            "push".to_owned(),
        ]);
        assert_eq!(args, soll);
        let ohne = befehl_bauen(
            git,
            true,
            Ort::Wegwerf {
                ordner,
                hookordner: None,
            },
            Ebenen::Fest,
            None,
            &[os("fetch")],
        )
        .expect("command");
        let ohne_args: Vec<&OsStr> = ohne.get_args().collect();
        // Two fixed values of every call in a repository stand here, before the switches of the events, but not where the human
        // logs in.
        let mut ohne_soll = netz_vorne("core.hooksPath=/dev/null", true, true);
        ohne_soll.push("fetch".to_owned());
        assert_eq!(ohne_args.len(), fest.len() + 4 + 1);
        assert_eq!(
            ohne_args,
            ohne_soll.iter().map(OsStr::new).collect::<Vec<_>>()
        );
        assert!(ohne_args.contains(&os("credential.helper=")));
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
        assert!(variablen.contains(&("GIT_NO_LAZY_FETCH".to_owned(), Some("1".to_owned()))));
        assert!(!mit_hook.get_envs().any(|(k, _)| k == "GIT_NO_LAZY_FETCH"));
        let mit_nutzer = befehl_bauen(
            git,
            true,
            Ort::Wegwerf {
                ordner,
                hookordner: Some(hooks),
            },
            Ebenen::WieDerPush,
            None,
            &[],
        )
        .expect("command");
        assert!(!mit_nutzer.get_envs().any(|(k, _)| k == "GIT_CONFIG_GLOBAL"));
        assert!(
            mit_nutzer
                .get_envs()
                .any(|(k, v)| k == "GIT_ALLOW_PROTOCOL" && v.is_some())
        );
    }
}

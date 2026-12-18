//! The places of the git calls of the host under Windows, with real folders below the folder of temporary files (by its final path).
//! What git itself makes of `core.hooksPath` is the case `win-g-hookpfad` of contract windows-einschluss, measured in the VM.

use std::path::PathBuf;

use super::*;

/// A new folder of this case below the folder of temporary files, by its final path without `\\?\`.
fn ordner(name: &str) -> PathBuf {
    let roh = std::env::temp_dir().join(format!("lauf-git-{name}-{}", std::process::id()));
    fs::create_dir_all(&roh).expect("folder");
    let echt = fs::canonicalize(&roh).expect("canonical");
    PathBuf::from(
        echt.to_str()
            .and_then(|t| t.strip_prefix(r"\\?\"))
            .expect("local path"),
    )
}

/// H12: without the folder of Windows git has no name and does not start, the same as without the folder of the programs; the
/// counter-probe has both and names `git.exe` with `PATH`, `SystemRoot` and its working folder.
#[test]
fn without_the_folder_of_windows_git_does_not_start() {
    let windows = Path::new(r"C:\Windows");
    let programme = PathBuf::from(r"C:\Program Files");
    let git = programm_aus(Some(programme.clone()), Some(windows));
    assert_eq!(
        git,
        Some(PathBuf::from(r"C:\Program Files\Git\cmd\git.exe"))
    );
    assert_eq!(programm_aus(Some(programme), None), None);
    assert_eq!(programm_aus(None, Some(windows)), None);
    let leer = Path::new(r"C:\Program Files\Werkbank\leer.gitconfig");
    for (p, w, l) in [
        (None, Some(windows), Some(leer)),
        (git.clone(), None, Some(leer)),
        (git.clone(), Some(windows), None),
        (None, None, None),
    ] {
        let c = leer_mit(p, w, l);
        assert_eq!(c.get_program(), "", "{w:?} {l:?}");
        assert!(c.get_envs().all(|(n, _)| n != "PATH" && n != "SystemRoot"));
        assert_eq!(c.get_current_dir(), None);
        assert!(c.get_envs().all(|(n, _)| n != "GIT_CEILING_DIRECTORIES"));
        assert!(c.get_envs().all(|(n, _)| n != "GIT_CONFIG_GLOBAL"));
        let mut c = c;
        assert!(c.output().is_err(), "a command with no name does not start");
    }
    let c = leer_mit(git, Some(windows), Some(leer));
    assert_eq!(c.get_program(), r"C:\Program Files\Git\cmd\git.exe");
    assert_eq!(c.get_current_dir(), Some(windows));
    assert!(c.get_envs().any(|(n, _)| n == "SystemRoot"));
    let wert = |name: &str| {
        c.get_envs()
            .find(|(n, _)| *n == name)
            .and_then(|(_, w)| w)
            .map(|w| w.to_string_lossy().into_owned())
    };
    assert_eq!(
        wert("GIT_CONFIG_GLOBAL").as_deref(),
        Some("C:/Program Files/Werkbank/leer.gitconfig")
    );
    assert_eq!(wert("GIT_CONFIG_NOSYSTEM").as_deref(), Some("1"));
}

/// Whether the command ran with an exit code of 0.
fn gelungen(c: &mut Command) -> bool {
    c.output().is_ok_and(|a| a.status.success())
}

/// A product folder of this case: the trampoline `bin\wb-dienst.exe` (as a name; the file is not needed) and the empty
/// configuration [`LEERE_KONFIG`]. The configuration belongs to the person first and is refused (counter-probe); then `icacls` gives
/// it the owner and the protected list of a file of the installer: owner the administrators, full access for `SYSTEM` and the
/// administrators, read and execute for the users. That needs an elevated token; without one the second path is `None`, and the
/// caller writes `NICHT GEMESSEN`.
fn produkt(name: &str) -> (PathBuf, Option<PathBuf>) {
    let p = ordner(name);
    let leer = p.join(LEERE_KONFIG);
    fs::write(&leer, "").expect("file");
    assert_eq!(leere_konfig(&leer), Err(PersonGrund::LeereKonfig));
    let verwaltet = gelungen(
        Command::new("icacls")
            .arg(&leer)
            .args(["/setowner", "*S-1-5-32-544"]),
    ) && gelungen(Command::new("icacls").arg(&leer).args([
        "/inheritance:r",
        "/grant:r",
        "*S-1-5-18:F",
        "*S-1-5-32-544:F",
        "*S-1-5-32-545:RX",
    ]));
    (p.clone(), verwaltet.then(|| p.join(r"bin\wb-dienst.exe")))
}

/// The one product of this test process: `vorbereiten` takes only one product folder per process, as one start does. Nothing
/// changes its empty configuration; the folder stays below the folder of temporary files, kept by the administrators.
fn gemeinsames_produkt() -> Option<&'static PathBuf> {
    static PRODUKT: OnceLock<Option<PathBuf>> = OnceLock::new();
    PRODUKT.get_or_init(|| produkt("produkt").1).as_ref()
}

/// The key that the VM writes into every configuration file of the system and of the person before `win-g-konfig-herkunft`.
const MARKE: &str = "werkbank.herkunftsmarke";

/// `win-g-konfig-herkunft` (H14): a git call of the host with its own environment reads no configuration but the command line and
/// the repository it names: not that of the system (`<Programme>\Git\etc\gitconfig`, `%ProgramData%\Git\config`), not that of the
/// person (`~\.gitconfig`, `~\.config\git\config`), not `XDG_CONFIG_HOME`. The environment of this test process may name all of them;
/// none comes through. Before the run the VM writes `[werkbank] herkunftsmarke = 1` into each of these files that it can make; the
/// case says on stderr whether `%ProgramData%\Git\config` was there (`GEMESSEN`) or not (`NICHT GEMESSEN`). It needs an elevated
/// token for the empty configuration of the product ([`produkt`]); without one it says `NICHT GEMESSEN` and checks nothing more.
#[test]
fn a_git_call_of_the_host_reads_no_configuration_of_the_system_or_the_person() {
    let zustand = ordner("herkunft");
    let Some(kind) = gemeinsames_produkt() else {
        let _ = writeln!(
            std::io::stderr(),
            "NICHT GEMESSEN win-g-konfig-herkunft: kein erhoehtes Token"
        );
        return;
    };
    assert_eq!(vorbereiten(&zustand, kind), Ok(()));
    let repo = zustand.join("repo");
    let d = crate::git_ordner::option("git-dir", &repo);
    let init = crate::git_ordner::git(&[
        d.as_os_str(),
        "init".as_ref(),
        "--quiet".as_ref(),
        "--bare".as_ref(),
    ]);
    assert!(matches!(init, Some((0, _))), "{init:?}");
    let liste = crate::git_ordner::git(&[
        d.as_os_str(),
        "config".as_ref(),
        "--show-origin".as_ref(),
        "--list".as_ref(),
        "-z".as_ref(),
    ]);
    let Some((0, aus)) = liste else {
        panic!("{liste:?}");
    };
    let aus = String::from_utf8_lossy(&aus).into_owned();
    // the origins: every other field of the list (origin NUL key=value NUL)
    let herkunft: Vec<&str> = aus
        .split('\0')
        .step_by(2)
        .filter(|h| !h.is_empty())
        .collect();
    let eigen = format!("file:{}", fuer_git(&repo.join("config")).to_string_lossy());
    for h in &herkunft {
        assert!(
            *h == "command line:" || h.eq_ignore_ascii_case(&eigen),
            "{h} in {aus:?}"
        );
    }
    assert!(!aus.contains(MARKE), "{aus:?}");
    let programmdaten = winsys::programmdaten().expect("ProgramData");
    let da = programmdaten.join(r"Git\config").is_file();
    let _ = writeln!(
        std::io::stderr(),
        "{} win-g-konfig-herkunft: %ProgramData%\\Git\\config {}",
        if da { "GEMESSEN" } else { "NICHT GEMESSEN" },
        if da { "da" } else { "fehlt" }
    );
    let _ = fs::remove_dir_all(&zustand);
}

/// H13: a git call of the host searches for no repository above the folder of Windows (`C:\.git`); it starts in that folder.
#[test]
fn a_git_call_of_the_host_looks_for_no_repository_at_the_drive_root() {
    let windows = winsys::windows_ordner().expect("folder of Windows");
    let wurzel = windows.ancestors().last().expect("root").to_path_buf();
    assert_eq!(wurzel.parent(), None);
    let befehl = crate::git_ordner::git_befehl(&[]);
    let decke = befehl
        .get_envs()
        .find(|(n, _)| *n == "GIT_CEILING_DIRECTORIES")
        .and_then(|(_, w)| w)
        .map(PathBuf::from);
    assert_eq!(decke, Some(wurzel));
    assert_eq!(befehl.get_current_dir(), Some(windows.as_path()));
}

/// K4-S9 (decision of the orchestrator, 16.12.2026): every git call of the host names `keine-hooks` below the trusted git as its hook
/// folder, never a folder of the person and never `/dev/null`. The check: git is a regular file, and below a file no folder can be
/// made; a folder in place of the program, and anything below it, is refused.
#[test]
fn the_hook_path_of_the_host_lies_below_the_program_of_git() {
    let git = git_programm().expect("place of git");
    assert_eq!(hookleer(&git), Ok(()));
    let wert = ohne_hooks();
    let wert = wert.to_str().expect("text");
    let soll = format!(
        "core.hooksPath={}",
        fuer_git(&git.join(KEINE_HOOKS)).to_string_lossy()
    );
    assert_eq!(wert, soll);
    assert!(
        !wert.contains("/dev/null") && !wert.contains("agenten"),
        "{wert}"
    );
    let befehl = crate::git_ordner::git_befehl(&[]);
    let args: Vec<String> = befehl
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(args.contains(&soll), "{args:?}");
    assert!(!args.iter().any(|a| a.contains("/dev/null")), "{args:?}");
    // a stand-in of the program: a file, below which nothing can be made
    let o = ordner("hookleer");
    let datei = o.join("git.exe");
    fs::write(&datei, "x").expect("file");
    assert_eq!(hookleer(&datei), Ok(()));
    assert!(fs::create_dir(datei.join(KEINE_HOOKS)).is_err());
    assert!(fs::write(datei.join(KEINE_HOOKS), "x").is_err());
    // a folder in its place, empty or with the hook folder below: refused
    let ordner_statt = o.join("ordner.exe");
    fs::create_dir(&ordner_statt).expect("folder");
    assert_eq!(hookleer(&ordner_statt), Err(PersonGrund::GitProgramm));
    fs::create_dir(ordner_statt.join(KEINE_HOOKS)).expect("folder");
    assert_eq!(hookleer(&ordner_statt), Err(PersonGrund::GitProgramm));
    assert_eq!(
        hookleer(&o.join("fehlt.exe")),
        Err(PersonGrund::GitProgramm)
    );
    let _ = fs::remove_dir_all(&o);
}

/// `win-g-hookpfad`, the counter-probe of git itself: a hook file in a folder that `core.hooksPath` names runs (the old value, a
/// folder of the person); with the new value below git no hook runs. Both with the same call of `update-ref`.
#[test]
fn a_hook_in_the_old_hook_folder_runs_and_none_below_git() {
    let git = git_programm().expect("place of git");
    let o = ordner("hookprobe");
    let repo = o.join("repo");
    let alt = o.join("keine-hooks");
    fs::create_dir(&alt).expect("folder");
    let marke = o.join("marke");
    let skript = format!(
        "#!/bin/sh\necho lief > '{}'\n",
        fuer_git(&marke).to_string_lossy()
    );
    fs::write(alt.join("reference-transaction"), skript).expect("hook");
    let lauf = |hooks: &OsString, args: &[&str]| {
        let mut c = Command::new(&git);
        c.env_clear()
            .envs(UMGEBUNG)
            .env("GIT_CONFIG_GLOBAL", fuer_git(&o.join("leer")))
            .env("GIT_AUTHOR_NAME", "a")
            .env("GIT_AUTHOR_EMAIL", "a@example.com")
            .env("GIT_COMMITTER_NAME", "a")
            .env("GIT_COMMITTER_EMAIL", "a@example.com")
            .arg("-c")
            .arg(hooks)
            .arg("-C")
            .arg(&repo)
            .args(args);
        if let Ok(w) = winsys::windows_ordner() {
            c.env("SystemRoot", w);
        }
        gelungen(&mut c)
    };
    fs::write(o.join("leer"), "").expect("file");
    fs::create_dir(&repo).expect("folder");
    let mut alter_wert = OsString::from("core.hooksPath=");
    alter_wert.push(fuer_git(&alt));
    let neuer_wert = ohne_hooks();
    assert!(lauf(&neuer_wert, &["init", "-q"]));
    assert!(lauf(
        &neuer_wert,
        &["commit", "-q", "--allow-empty", "-m", "eins"]
    ));
    let _ = fs::remove_file(&marke);
    assert!(lauf(&neuer_wert, &["update-ref", "refs/heads/neu", "HEAD"]));
    assert!(!marke.exists(), "below git no hook runs");
    assert!(lauf(&alter_wert, &["update-ref", "refs/heads/alt", "HEAD"]));
    assert!(marke.exists(), "the hook of the old folder runs");
    let _ = fs::remove_dir_all(&o);
}

/// `GIT_CONFIG_GLOBAL` of the host (decision of the orchestrator, 16.12.2026): with a mark in the global configuration of the person
/// (`~\.gitconfig` by `HOME` and `USERPROFILE`), the call of the host does not read it; the counter-probe without the setting reads
/// it. The empty file here is one of this case: [`leere_konfig`] is its own case.
#[test]
fn the_global_configuration_of_the_person_stays_unread() {
    let git = git_programm().expect("place of git");
    let o = ordner("global");
    let heim = o.join("heim");
    fs::create_dir(&heim).expect("folder");
    fs::write(
        heim.join(".gitconfig"),
        "[werkbank]\n\therkunftsmarke = 1\n",
    )
    .expect("file");
    let leer = o.join(LEERE_KONFIG);
    fs::write(&leer, "").expect("file");
    let lesen = |mit: bool| {
        let mut c = leer_mit(
            Some(git.clone()),
            winsys::windows_ordner().ok().as_deref(),
            Some(&leer),
        );
        c.env("HOME", &heim)
            .env("USERPROFILE", &heim)
            .args(["config", "--global", "--get", MARKE]);
        if !mit {
            c.env_remove("GIT_CONFIG_GLOBAL");
        }
        c.output().expect("git")
    };
    let mit = lesen(true);
    assert_eq!(mit.status.code(), Some(1), "{mit:?}");
    assert_eq!(mit.stdout, Vec::<u8>::new());
    let ohne = lesen(false);
    assert!(ohne.status.success(), "{ohne:?}");
    assert_eq!(ohne.stdout, b"1\n");
    let _ = fs::remove_dir_all(&o);
}

/// The empty configuration of the product: a file of the person is refused ([`produkt`]); kept as by the installer, the empty
/// file passes, `vorbereiten` with it, and `git_leer` names git. One byte, a missing file and a folder in its place are refused
/// (on a second product of this case, so that the shared one stays whole); a second product folder in the same process too.
/// Without an elevated token only the first part runs, with `NICHT GEMESSEN` on stderr.
#[test]
fn the_empty_configuration_of_the_product_is_kept_by_the_administrators() {
    assert_eq!(
        leere_konfig(&ordner("keine").join(LEERE_KONFIG)),
        Err(PersonGrund::LeereKonfig)
    );
    let zustand = ordner("leer-zustand");
    let (Some(kind), (p, Some(anderes))) = (gemeinsames_produkt(), produkt("leer-einzeln")) else {
        let _ = writeln!(
            std::io::stderr(),
            "NICHT GEMESSEN leere Konfiguration des Produkts: kein erhoehtes Token"
        );
        return;
    };
    assert_eq!(vorbereiten(&zustand, kind), Ok(()));
    assert_ne!(git_leer().get_program(), "");
    let leer = p.join(LEERE_KONFIG);
    assert_eq!(leere_konfig(&leer), Ok(()));
    // another product in the same process
    assert_eq!(
        vorbereiten(&zustand, &anderes),
        Err(PersonGrund::LeereKonfig)
    );
    fs::write(&leer, "x").expect("write as administrator");
    assert_eq!(leere_konfig(&leer), Err(PersonGrund::LeereKonfig));
    fs::remove_file(&leer).expect("remove");
    assert_eq!(leere_konfig(&leer), Err(PersonGrund::LeereKonfig));
    fs::create_dir(&leer).expect("folder");
    assert_eq!(leere_konfig(&leer), Err(PersonGrund::LeereKonfig));
    let _ = fs::remove_dir_all(&p);
    let _ = baum_loeschen(&zustand);
    let _ = fs::remove_dir_all(&zustand);
}

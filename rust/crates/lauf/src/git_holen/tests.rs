//! The steps around the harness with real git, in the world of `git_ordner`. In place of the short enclosure a plain shell runs the
//! scripts ([`schale`]); the real enclosure runs in `tests/git_holen.rs`.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::process::{Command, Stdio};

use super::*;
use crate::git_ordner::tests::{Welt, bis_frei, g, s, stand};

/// A refusal of the fetch: what spoils the bundle, the limit of the size and the reason.
type Fall = (&'static str, u64, fn(&Path), BuendelGrund);

fn pfad_text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Runs the argv of a short enclosure in a plain shell; the form is the one of [`Einschluss`].
#[allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]
fn schale(_: Option<&Path>, argv: Vec<String>, _: Duration) -> KurzEnde {
    let aus = Command::new("/bin/sh")
        .args(&argv[1..])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("shell");
    Some((aus.status.code(), aus.stderr))
}

/// Runs a shell text in `ordner` with git for the set-up.
fn sh(ordner: &Path, text: &str) -> String {
    let aus = Command::new("/bin/sh")
        .args(["-ec", text])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t")
        .current_dir(ordner)
        .output()
        .expect("shell");
    assert!(
        aus.status.success(),
        "{text}: {}",
        String::from_utf8_lossy(&aus.stderr)
    );
    String::from_utf8(aus.stdout)
        .expect("utf-8")
        .trim_end()
        .to_owned()
}

/// A start of `agent-1` up to the hand-over.
fn starten(w: &Welt) -> git_ordner::Einrichtung {
    let mut e = w
        .schritt(Some(&w.angaben()), &[], &w.arbeit)
        .expect("start")
        .expect("git part");
    assert_eq!(e.arbeit.vor_harness(&mut schale), Ok(String::new()));
    e
}

/// A commit of the agent on its current branch, past the hooks.
fn commit(w: &Welt, datei: &str) {
    fs::write(w.arbeit.join(datei), datei).expect("file");
    g(&w.arbeit, &["add", datei]);
    g(&w.arbeit, &["commit", "-q", "--no-verify", "-m", datei]);
}

/// The refs of the person below `refs/agenten/`, without the anchor.
fn geholt(w: &Welt) -> Vec<String> {
    g(
        &w.person,
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/agenten",
        ],
    )
    .lines()
    .filter(|z| !z.contains("/basis "))
    .map(str::to_owned)
    .collect()
}

fn zweig(w: &Welt, name: &str) -> String {
    format!(
        "refs/agenten/agent-1/zweige/{name} {}",
        g(&w.arbeit, &["rev-parse", name]).trim_end()
    )
}

/// Every ref of the person outside `refs/agenten/`.
fn refs_der_person(w: &Welt) -> String {
    g(
        &w.person,
        &["for-each-ref", "refs/heads", "refs/tags", "refs/remotes"],
    )
}

fn ablage(w: &Welt) -> PathBuf {
    w.eintraege()
        .into_iter()
        .find(|p| p.extension().is_some())
        .expect("record")
        .with_extension("")
}

fn leer(ordner: &Path) -> bool {
    fs::read_dir(ordner).expect("folder").next().is_none()
}

fn vermerk(w: &Welt) -> bool {
    let datei = ablage(w).with_extension("json");
    let text = fs::read_to_string(datei).expect("record");
    serde_json::from_str::<serde_json::Value>(&text).expect("json")["geholt"] == true
}

fn meldung(w: &Welt, grund: BuendelGrund) -> String {
    format!(
        "lauf.git_buendel: Arbeit des Agenten nicht geholt\nlauf.git_buendel grund={}\nlauf.git_pfad: {}\n",
        grund.wort(),
        s(&w.arbeit)
    )
}

#[test]
fn the_branches_of_the_agent_come_to_the_person_and_nothing_else_changes() {
    let w = Welt::neu();
    let vorher = refs_der_person(&w);
    let mut e = starten(&w);
    assert!(!vermerk(&w), "the hand-over says: still to fetch");
    commit(&w, "eins");
    g(&w.arbeit, &["checkout", "-q", "-b", "neu/zweig"]);
    commit(&w, "zwei");
    g(&w.arbeit, &["tag", "marke"]);
    assert_eq!(e.arbeit.nach_harness(&mut schale, false), "");
    assert!(vermerk(&w));
    assert_eq!(geholt(&w), [zweig(&w, "main"), zweig(&w, "neu/zweig")]);
    assert_eq!(refs_der_person(&w), vorher);
    assert!(!w.git.join("FETCH_HEAD").exists());
    assert!(leer(&ablage(&w)), "no bundle and no quarantine is left");
    // the objects are at the person himself, not borrowed from the quarantine
    g(&w.person, &["fsck", "--connectivity-only"]);
    drop(e);
    // the next session: a branch the agent removed stays, a rewritten one moves
    let mut e = starten(&w);
    let alt = zweig(&w, "neu/zweig");
    g(&w.person, &["config", "fetch.prune", "true"]);
    // a branch with the name of the anchor does not touch it
    let anker = g(&w.person, &["rev-parse", "refs/agenten/agent-1/basis"]);
    g(&w.arbeit, &["checkout", "-q", "main"]);
    g(&w.arbeit, &["branch", "-q", "-D", "neu/zweig"]);
    g(&w.arbeit, &["reset", "-q", "--hard", "HEAD~1"]);
    commit(&w, "anders");
    g(&w.arbeit, &["branch", "basis"]);
    assert_eq!(e.arbeit.nach_harness(&mut schale, false), "");
    assert_eq!(geholt(&w), [zweig(&w, "main"), alt]);
    let zweige = "refs/agenten/agent-1/zweige/basis";
    assert_eq!(
        g(&w.person, &["rev-parse", zweige]),
        g(&w.arbeit, &["rev-parse", "basis"])
    );
    assert_eq!(
        g(&w.person, &["rev-parse", "refs/agenten/agent-1/basis"]),
        anker
    );
}

/// The host reads nothing of the repository of the agent after the bundle: a broken configuration there changes nothing.
#[test]
fn a_broken_configuration_of_the_agent_does_not_hinder_the_fetch() {
    let w = Welt::neu();
    let mut e = starten(&w);
    commit(&w, "eins");
    let soll = zweig(&w, "main");
    let mut laufen = |o: Option<&Path>, argv, frist| {
        let r = schale(o, argv, frist);
        fs::write(w.arbeit.join(".git/config"), "kaputt [").expect("write");
        r
    };
    assert_eq!(e.arbeit.nach_harness(&mut laufen, false), "");
    assert_eq!(geholt(&w), [soll]);
}

#[test]
fn without_a_new_commit_there_is_one_line_and_no_ref() {
    let w = Welt::neu();
    let mut e = starten(&w);
    fs::write(w.arbeit.join("ungesichert"), "x").expect("file");
    assert_eq!(e.arbeit.nach_harness(&mut schale, false), HINWEIS_LEER);
    assert!(geholt(&w).is_empty() && vermerk(&w) && leer(&ablage(&w)));
}

/// `g-aufbau-kopie`: a full copy has no anchor, and when its base is gone at the person the bundle carries the whole history.
#[test]
fn a_full_copy_comes_back_with_and_without_its_base_at_the_person() {
    for weg in [false, true] {
        let w = Welt::neu();
        w.zustimmung("ohne-anker");
        let mut e = starten(&w);
        commit(&w, "eins");
        if weg {
            g(&w.person, &["checkout", "-q", "--orphan", "frisch"]);
            g(&w.person, &["commit", "-q", "--no-verify", "-m", "frisch"]);
            g(&w.person, &["branch", "-q", "-D", "main", "zwei"]);
            g(&w.person, &["tag", "-d", "t"]);
            sh(
                &w.person,
                "git reflog expire --expire=now --all; git gc -q --prune=now",
            );
        }
        assert_eq!(e.arbeit.nach_harness(&mut schale, false), "", "{weg}");
        assert_eq!(geholt(&w), [zweig(&w, "main")], "{weg}");
    }
}

/// What spoils a bundle, with the limit and the reason.
fn verdorben() -> [Fall; 10] {
    [
        (
            "link",
            BUENDEL_MAX,
            |b| {
                let daneben = b.with_extension("echt");
                fs::rename(b, &daneben).expect("rename");
                symlink(daneben, b).expect("link");
            },
            BuendelGrund::Art,
        ),
        (
            "pipe",
            BUENDEL_MAX,
            |b| {
                fs::remove_file(b).expect("remove");
                sh(b.parent().expect("folder"), "mkfifo agent-1.bundle");
            },
            BuendelGrund::Art,
        ),
        (
            "folder",
            BUENDEL_MAX,
            |b| {
                fs::remove_file(b).expect("remove");
                fs::create_dir(b).expect("folder");
            },
            BuendelGrund::Art,
        ),
        (
            "missing",
            BUENDEL_MAX,
            |b| fs::remove_file(b).expect("remove"),
            BuendelGrund::Art,
        ),
        (
            "second name",
            BUENDEL_MAX,
            |b| {
                fs::hard_link(b, b.with_extension("zwei")).expect("link");
            },
            BuendelGrund::Verweise,
        ),
        ("size", 100, |_| {}, BuendelGrund::Groesse),
        (
            "garbage",
            BUENDEL_MAX,
            |b| fs::write(b, "x").expect("write"),
            BuendelGrund::Quarantaene,
        ),
        (
            "changed",
            BUENDEL_MAX,
            |b| {
                let mut t = fs::read(b).expect("read");
                let mitte = t.len() - 40;
                t[mitte..mitte + 8].fill(0x55);
                fs::write(b, t).expect("write");
            },
            BuendelGrund::Quarantaene,
        ),
        (
            "cut",
            BUENDEL_MAX,
            |b| {
                let t = fs::read(b).expect("read");
                fs::write(b, &t[..t.len() - 30]).expect("write");
            },
            BuendelGrund::Quarantaene,
        ),
        (
            "folder open",
            BUENDEL_MAX,
            |b| {
                let o = b.parent().expect("folder");
                fs::set_permissions(o, fs::Permissions::from_mode(0o755)).expect("mode");
            },
            BuendelGrund::Pfad,
        ),
    ]
}

/// Every refusal of the file: nothing comes to the person, the working folder stays byte for byte, bundle and quarantine go, the
/// record still says that the work is to fetch. The counter-probe is the same call with the untouched bundle.
#[test]
fn a_spoiled_bundle_is_refused_with_its_reason_and_leaves_nothing() {
    for (name, max, verderben, grund) in verdorben() {
        let w = Welt::neu();
        let mut e = starten(&w);
        commit(&w, "eins");
        e.arbeit.agent.grenzen.buendel = max;
        let vorher = (stand(&w.arbeit), stand(&w.person));
        let mut laufen = |o: Option<&Path>, argv, frist| {
            let r = schale(o, argv, frist);
            verderben(&o.expect("folder").join("agent-1.bundle"));
            r
        };
        assert_eq!(
            e.arbeit.nach_harness(&mut laufen, false),
            meldung(&w, grund),
            "{name}"
        );
        assert_eq!((stand(&w.arbeit), stand(&w.person)), vorher, "{name}");
        assert!(leer(&ablage(&w)) && !vermerk(&w), "{name}");
        // counter-probe, and the work is not lost
        e.arbeit.agent.grenzen.buendel = BUENDEL_MAX;
        assert_eq!(e.arbeit.nach_harness(&mut schale, false), "", "{name}");
        assert_eq!(geholt(&w), [zweig(&w, "main")], "{name}");
    }
}

#[test]
fn a_failed_enclosure_and_a_fetch_out_of_time_are_named() {
    let w = Welt::neu();
    let mut e = starten(&w);
    commit(&w, "eins");
    for ende in [
        None,
        Some((Some(41), Vec::new())),
        Some((None, STARTER_ABBRUCH.to_vec())),
    ] {
        let mut laufen = |_: Option<&Path>, _: Vec<String>, _: Duration| ende.clone();
        assert_eq!(
            e.arbeit.nach_harness(&mut laufen, false),
            meldung(&w, BuendelGrund::Einschluss)
        );
        // the starter refused the harness already: no second message
        assert_eq!(e.arbeit.nach_harness(&mut laufen, true), "");
        assert!(!vermerk(&w));
    }
    e.arbeit.agent.grenzen.frist = Duration::ZERO;
    let text = e.arbeit.nach_harness(&mut schale, false);
    assert!(
        text.starts_with(&meldung(&w, BuendelGrund::Frist)),
        "{text}"
    );
    assert!(geholt(&w).is_empty() && leer(&ablage(&w)));
    e.arbeit.agent.grenzen.frist = FRIST;
    assert_eq!(e.arbeit.nach_harness(&mut schale, false), "");
}

/// The quarantine checks the objects: a tree with an entry `.git` does not reach the person. Counter-probe: a fetch without the
/// check takes the same bundle.
#[test]
fn a_tree_that_git_forbids_stays_out() {
    let w = Welt::neu();
    let mut e = starten(&w);
    sh(
        &w.arbeit,
        "b=$(echo x | git hash-object -w --stdin)\n\
         t=$(printf '100644 blob %s\\t.git\\n' \"$b\" | git mktree)\n\
         git update-ref refs/heads/boese \"$(git commit-tree \"$t\" -p HEAD -m boese)\"",
    );
    let kopie = w.zustand.join("kopie.bundle");
    let mut laufen = |o: Option<&Path>, argv, frist| {
        let r = schale(o, argv, frist);
        fs::copy(o.expect("folder").join("agent-1.bundle"), &kopie).expect("copy");
        r
    };
    assert_eq!(
        e.arbeit.nach_harness(&mut laufen, false),
        meldung(&w, BuendelGrund::Quarantaene)
    );
    assert_eq!(geholt(&w), Vec::<String>::new());
    g(
        &w.person,
        &[
            "fetch",
            "-q",
            s(&kopie),
            "refs/heads/boese:refs/heads/boese",
        ],
    );
}

/// The person has a ref in the place of the folder of the branches: none of them comes.
#[test]
fn a_ref_in_the_way_refuses_every_branch() {
    let w = Welt::neu();
    let mut e = starten(&w);
    commit(&w, "eins");
    g(&w.arbeit, &["branch", "a"]);
    g(
        &w.person,
        &["update-ref", "refs/agenten/agent-1/zweige/main/x", "main"],
    );
    let vorher = geholt(&w);
    assert_eq!(
        e.arbeit.nach_harness(&mut schale, false),
        meldung(&w, BuendelGrund::Holen)
    );
    assert_eq!(geholt(&w), vorher);
    assert!(leer(&ablage(&w)));
}

/// What the agent put into the folder for the bundle is never followed: a link to a folder of the person stays without effect on it.
#[test]
fn the_cleaning_follows_no_link_of_the_agent() {
    let w = Welt::neu();
    let mut e = starten(&w);
    commit(&w, "eins");
    let fremd = w.heim.join("pack");
    fs::create_dir(&fremd).expect("folder");
    fs::write(fremd.join("a"), "x").expect("file");
    fs::set_permissions(fremd.join("a"), fs::Permissions::from_mode(0o640)).expect("mode");
    let mut laufen = |o: Option<&Path>, argv, frist| {
        let r = schale(o, argv, frist);
        let objekte = o.expect("folder").join("repo/objects");
        fs::create_dir_all(&objekte).expect("folder");
        symlink(&fremd, objekte.join("pack")).expect("link");
        r
    };
    assert_eq!(e.arbeit.nach_harness(&mut laufen, false), "");
    assert!(leer(&ablage(&w)));
    let m = fs::metadata(fremd.join("a")).expect("file");
    assert_eq!(m.permissions().mode() & 0o777, 0o640);
}

/// A session that ended hard: the next start fetches its work before the harness, and a fault there is only a message.
#[test]
fn the_next_start_fetches_what_a_hard_end_left() {
    let w = Welt::neu();
    let e = starten(&w);
    commit(&w, "eins");
    // a quarantine of the ended session
    let rest = ablage(&w).join("q-rest");
    fs::create_dir_all(&rest).expect("folder");
    fs::set_permissions(ablage(&w), fs::Permissions::from_mode(0o700)).expect("mode");
    drop(e);
    let mut e = w
        .schritt(Some(&w.angaben()), &[], &w.arbeit)
        .expect("start")
        .expect("git part");
    let mut nur_pruefen = |o: Option<&Path>, argv: Vec<String>, frist| {
        if o.is_some() {
            return None;
        }
        schale(o, argv, frist)
    };
    assert_eq!(
        e.arbeit.vor_harness(&mut nur_pruefen),
        Ok(meldung(&w, BuendelGrund::Einschluss))
    );
    assert!(geholt(&w).is_empty() && !vermerk(&w));
    drop(e);
    let e = starten(&w);
    assert_eq!(geholt(&w), [zweig(&w, "main")]);
    assert!(!rest.exists() && !vermerk(&w));
    drop(e);
}

#[test]
fn a_later_start_needs_a_whole_repository_without_a_gitlink() {
    let w = Welt::neu();
    let mut e = starten(&w);
    commit(&w, "eins");
    assert_eq!(e.arbeit.nach_harness(&mut schale, false), "");
    drop(e);
    let pruefen = |laufen: &mut Einschluss| {
        let mut e = w
            .schritt(Some(&w.angaben()), &[], &w.arbeit)
            .expect("start")
            .expect("git part");
        e.arbeit.vor_harness(laufen)
    };
    assert_eq!(
        pruefen(&mut |_, _, _| Some((Some(5), STARTER_ABBRUCH.to_vec()))),
        Err(Fehler::EinschlussFehlt)
    );
    assert_eq!(pruefen(&mut |_, _, _| None), Err(Fehler::GitAgentKaputt));
    // a gitlink in the index alone
    let eintrag = format!("160000,{},sub", "1".repeat(40));
    g(
        &w.arbeit,
        &["update-index", "--add", "--cacheinfo", &eintrag],
    );
    assert_eq!(
        pruefen(&mut schale),
        Err(Fehler::GitInneresRepo(vec!["sub".to_owned()]))
    );
    g(&w.arbeit, &["update-index", "--force-remove", "sub"]);
    assert_eq!(pruefen(&mut schale), Ok(String::new()));
    // a missing object
    let hash = g(&w.arbeit, &["rev-parse", "HEAD:eins"]);
    let (ordner, name) = hash.trim_end().split_at(2);
    let objekt = w.arbeit.join(".git/objects").join(ordner).join(name);
    fs::remove_file(objekt).expect("object");
    // the person has it since the fetch, and the clone borrows there
    assert_eq!(pruefen(&mut schale), Ok(String::new()));
    commit(&w, "zwei");
    let hash = g(&w.arbeit, &["rev-parse", "HEAD:zwei"]);
    let (ordner, name) = hash.trim_end().split_at(2);
    let objekt = w.arbeit.join(".git/objects").join(ordner).join(name);
    fs::remove_file(objekt).expect("object");
    assert_eq!(pruefen(&mut schale), Err(Fehler::GitAgentKaputt));
}

/// An inner repository: a warning after the harness, the end of the next start. The same for a gitlink in a fetched branch.
#[test]
fn inner_repositories_warn_afterwards_and_end_the_next_start() {
    let w = Welt::neu();
    let mut e = starten(&w);
    let innen = w.arbeit.join("a\nb/.GIT");
    fs::create_dir_all(&innen).expect("folder");
    let zeilen = |p: &str| {
        format!("lauf.git_inneres_repo: Inneres Repo im Ordner des Agenten\nlauf.git_pfad: {p}\n")
    };
    let gezeigt = pfad_text(&innen).replace('\n', "?");
    assert_eq!(
        e.arbeit.nach_harness(&mut schale, false),
        format!("{HINWEIS_LEER}{}", zeilen(&gezeigt))
    );
    drop(e);
    let start = || {
        w.schritt(Some(&w.angaben()), &[], &w.arbeit)
            .map(|e| e.is_some())
    };
    assert_eq!(
        start(),
        Err(Fehler::GitInneresRepo(vec![pfad_text(&innen)]))
    );
    fs::remove_dir(&innen).expect("remove");
    assert_eq!(start(), Ok(true));
    // a gitlink in a commit: once, though index and branch both name it
    let mut e = starten(&w);
    let eintrag = format!("160000,{},sub", "1".repeat(40));
    g(
        &w.arbeit,
        &["update-index", "--add", "--cacheinfo", &eintrag],
    );
    g(&w.arbeit, &["commit", "-q", "--no-verify", "-m", "sub"]);
    assert_eq!(e.arbeit.nach_harness(&mut schale, false), zeilen("sub"));
    assert_eq!(geholt(&w), [zweig(&w, "main")]);
    drop(e);
    assert_eq!(start(), Err(Fehler::GitInneresRepo(vec!["sub".to_owned()])));
}

#[test]
fn the_names_git_takes_for_its_folder() {
    for ja in [
        ".git",
        ".GIT",
        ".Git",
        "git~1",
        "GIT~1",
        ".git.",
        ".git ",
        ".git . .",
        "git~1 .",
        ".git::$INDEX_ALLOCATION",
        ".git:x",
        ".g\u{200c}it",
        "\u{feff}.git",
        ".gi\u{202e}t",
        ".git\u{206a}",
        ".git\\config",
        "a\\.git",
    ] {
        assert!(ist_git_name(ja.as_bytes()), "{ja:?}");
    }
    for nein in [
        "git",
        ".gitignore",
        ".github",
        ".gitmodules",
        "git~2",
        ".git~1",
        "x.git",
        " .git",
        ".gi\u{200b}t",
        "",
        ".",
    ] {
        assert!(!ist_git_name(nein.as_bytes()), "{nein:?}");
    }
}

/// Only the repository at the top is the agent's; links are not followed; a closed folder and the end of the time are finds.
#[test]
fn the_search_sees_every_kind_of_entry_and_follows_no_link() {
    let w = Welt::neu();
    let o = &w.arbeit;
    let bis = || Instant::now() + FRIST;
    fs::create_dir_all(o.join(".git/x/.git")).expect("folder");
    fs::create_dir_all(o.join("a/b")).expect("folder");
    symlink(&w.person, o.join("verweis")).expect("link");
    assert_eq!(innere_repos(o, bis()), Vec::<PathBuf>::new());
    fs::write(o.join("a/b/.git"), "").expect("file");
    symlink("/nirgends", o.join("a/git~1")).expect("link");
    assert_eq!(
        innere_repos(o, bis()),
        [o.join("a/b/.git"), o.join("a/git~1")]
    );
    assert_eq!(innere_repos(o, Instant::now()), std::slice::from_ref(o));
    fs::set_permissions(o.join("a"), fs::Permissions::from_mode(0o000)).expect("mode");
    let zu = innere_repos(o, bis());
    fs::set_permissions(o.join("a"), fs::Permissions::from_mode(0o700)).expect("mode");
    assert_eq!(zu, [o.join("a")]);
}

#[test]
fn the_call_holen_has_one_form() {
    let aufruf = |args: &[&str]| {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        holen_aufruf(&args).map(Path::to_path_buf)
    };
    assert_eq!(
        aufruf(&["holen", "--buendel", "/a"]),
        Some(PathBuf::from("/a"))
    );
    for nein in [
        &["holen"][..],
        &["holen", "--buendel"],
        &["holen", "--buendel", "/a", "b"],
        &["--buendel", "holen", "/a"],
        &["start.json"],
    ] {
        assert_eq!(aufruf(nein), None, "{nein:?}");
    }
}

/// `holen` for the bundle a hard end left: fetched once; every other path, a path of another form, a missing key and a running
/// session are refused.
#[test]
fn a_bundle_left_behind_is_fetched_only_from_its_own_place() {
    let w = Welt::neu();
    let e = starten(&w);
    commit(&w, "eins");
    let ablage = ablage(&w);
    let ausgabe = ausgabe_neu(&ablage, None).expect("folder");
    let buendel = ausgabe.join("agent-1.bundle");
    let basis = e.arbeit.eintrag.basis.clone();
    let argv = e
        .arbeit
        .argv(BUENDEL_SKRIPT, "lauf-buendel", [pfad_text(&buendel), basis]);
    assert_eq!(schale(None, argv, FRIST).expect("shell").0, Some(0));
    let tor = w.tor();
    let kind = Path::new("");
    let einmal = |p: &Path| holen_mit(&w.zustand, kind, Some(&tor), p, Grenzen::aus(|_| None));
    // after `drop(e)` the lock of the agent may stand a moment longer (see `bis_frei`)
    let holen = |p: &Path| bis_frei(|| einmal(p));
    // the lock stands on purpose: asked once, no waiting
    let belegt = einmal(&buendel);
    assert!(
        matches!(
            belegt,
            Err(Fehler::GitPerson {
                grund: PersonGrund::Belegt,
                ..
            })
        ),
        "{belegt:?}"
    );
    drop(e);
    let daneben = ausgabe.join("agent-2.bundle");
    fs::copy(&buendel, &daneben).expect("copy");
    let fremd = w.zustand.join("agent-1.bundle");
    fs::copy(&buendel, &fremd).expect("copy");
    for nein in [
        daneben,
        fremd,
        ausgabe.join("../ausgabe/agent-1.bundle"),
        ausgabe.join("./agent-1.bundle"),
        ausgabe.clone(),
        w.zustand
            .join(AGENTEN)
            .join("0".repeat(64))
            .join("ausgabe/agent-1.bundle"),
        PathBuf::from("agent-1.bundle"),
    ] {
        assert_eq!(
            holen(&nein),
            Err(Fehler::GitBuendel {
                grund: BuendelGrund::Pfad,
                pfad: nein.clone()
            }),
            "{nein:?}"
        );
    }
    assert!(holen_mit(&w.zustand, kind, None, &buendel, Grenzen::aus(|_| None)).is_err());
    assert!(geholt(&w).is_empty() && buendel.is_file());
    assert_eq!(holen(&buendel), Ok(String::new()));
    assert_eq!(geholt(&w), [zweig(&w, "main")]);
    assert!(vermerk(&w) && leer(&ablage));
    // the second call finds no bundle any more
    assert!(matches!(
        holen(&buendel),
        Err(Fehler::GitBuendel {
            grund: BuendelGrund::Pfad,
            ..
        })
    ));
}

#[test]
fn the_variables_only_lower_the_limits_and_only_in_the_test_environment() {
    let mit = |paare: &[(&str, &str)]| {
        Grenzen::aus(|n| {
            paare
                .iter()
                .find(|(k, _)| *k == n)
                .map(|(_, v)| (*v).to_owned())
        })
    };
    let fest = Grenzen {
        buendel: BUENDEL_MAX,
        frist: FRIST,
        hartes_ende: false,
    };
    let werte = [
        ("WB_TEST_BUENDEL_MAX", "7"),
        ("WB_TEST_GIT_FRIST_MS", "9"),
        ("WB_TEST_HARTES_ENDE", "1"),
    ];
    assert_eq!(mit(&werte), fest);
    let test = ("WB_TESTUMGEBUNG", "1");
    assert_eq!(
        mit(&[test, werte[0], werte[1], werte[2]]),
        Grenzen {
            buendel: 7,
            frist: Duration::from_millis(9),
            hartes_ende: true
        }
    );
    assert_eq!(
        mit(&[
            test,
            ("WB_TEST_BUENDEL_MAX", "99999999999"),
            ("WB_TEST_GIT_FRIST_MS", "999999999"),
            ("WB_TEST_HARTES_ENDE", "ja"),
        ]),
        fest
    );
}

/// At the limit the children go with the call; a reader that has enough ends it at once.
#[test]
fn a_call_ends_at_its_limit_with_its_children() {
    let shell = |text: &str| {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", text]).stderr(Stdio::null());
        c
    };
    let kurz = Duration::from_millis(700);
    assert_eq!(mit_frist(shell("exit 0"), FRIST, |_| false), Ende::Gut);
    assert_eq!(mit_frist(shell("exit 3"), FRIST, |_| false), Ende::Schlecht);
    assert_eq!(
        mit_frist(Command::new("/nirgends"), FRIST, |_| false),
        Ende::Schlecht
    );
    let mut text = Vec::new();
    let beginn = Instant::now();
    let ende = mit_frist(shell("sleep 60 & echo $!; wait"), kurz, |s| {
        text.extend_from_slice(s);
        false
    });
    assert_eq!(ende, Ende::Frist);
    assert!(beginn.elapsed() < Duration::from_secs(30));
    let enkel: i32 = String::from_utf8(text)
        .expect("utf-8")
        .trim()
        .parse()
        .expect("number");
    let pid = rustix::process::Pid::from_raw(enkel).expect("pid");
    let bis = Instant::now() + Duration::from_secs(30);
    while rustix::process::test_kill_process(pid).is_ok() {
        assert!(Instant::now() < bis, "the child of the call still lives");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        mit_frist(shell("echo x; sleep 60"), FRIST, |_| true),
        Ende::Gut
    );
}

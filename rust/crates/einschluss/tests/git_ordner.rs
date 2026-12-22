//! The repository of the agent in the enclosure, with real `bwrap` and real git (contract 1, "Eigener Git-Ordner des
//! Agenten"; Linux, feature `attrappe`).
//!
//! The cases of the contract by their names:
//! - `g-einschluss-nur-objekte`: the agent reads the objects of the person and nothing else of that repository; no attack from
//!   inside changes a byte of it. Counter-probe: with the bind made writable, or with the whole git folder bound writable, the
//!   same attacks reach the person.
//! - `g-ablauf-drei-schluessel`: the normal flow of the agent with exactly the variables of the session, each command with rc 0,
//!   no lock file left, the hook runs. Counter-probe: without the identity in the clone the commit fails.
//! - `g-umgebung-genau`: the hook runs through the environment. Counter-probe: without `GIT_CONFIG_KEY_0` it does not.
//! - `g-umgebung-protokoll`: `GIT_ALLOW_PROTOCOL=https:ssh` refuses a local path. Counter-probe: with `https:ssh:file` it goes
//!   through.
//! - `g-anker-gc`: the repository of the agent survives a clean-up of the person. Counter-probe: without the anchor it breaks.
//! - `h-ohne-hook-restwege`: the ways that never ask a hook reach the stand-in server. They stay open by design: the boundary is
//!   the push of the person and the server (A160); `pre-commit` and `pre-push` are aids, not a boundary.
//!
//! Without `/usr/bin/bwrap` or `/usr/bin/git` every case fails loudly (it never passes in silence).
#![cfg(all(target_os = "linux", feature = "attrappe"))]

mod gemeinsam;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use einschluss::Profil;
use gemeinsam::{ANKER, GitWelt, HOOK_COMMIT, HOOK_PUSH, Welt, davor, git_aussen, lauf};

const FRIST: Duration = Duration::from_secs(60);

/// The program of the tool cell.
const ZELLE: &str = env!("CARGO_BIN_EXE_werkbank-zelle");

/// Both programs must be there: a missing one is a red case, never a skipped one.
fn werkzeuge_da() {
    gemeinsam::userns_voraussetzung();
    for programm in ["/usr/bin/bwrap", "/usr/bin/git"] {
        assert!(
            Path::new(programm).is_file(),
            "{programm} is missing: the cases of the git folder cannot run and do not pass"
        );
    }
}

/// The list of the enclosure of `g`, with the stand-in server bound writable (it stands for the server outside).
fn liste(welt: &Welt, g: &GitWelt) -> Vec<String> {
    let profil =
        Profil::bauen(&welt.beschreibung_git(g)).expect("profile with the git part builds");
    let z = g.ziel.to_string_lossy();
    davor(&profil.argumente(), &["--bind", &z, &z])
}

/// The list with `--bind <ort> <ort>` in place of the read-only bind of the objects.
fn schreibbar(args: &[String], g: &GitWelt, ort: &Path) -> Vec<String> {
    let objekte = g.git.join("objects").to_string_lossy().into_owned();
    let i = args
        .windows(3)
        .position(|w| w[0] == "--ro-bind" && w[1] == objekte && w[2] == objekte)
        .expect("the bind of the objects");
    let ort = ort.to_string_lossy().into_owned();
    let mut r = args.to_vec();
    r.splice(i..i + 3, ["--bind".to_owned(), ort.clone(), ort]);
    r
}

/// Runs `skript` with `sh` in the enclosure of `args`, in the working folder. The script sees `$G` (the git folder of the
/// person), `$A` (the working folder), `$Z` (the stand-in server) and `$O` (one loose object of the person).
fn drinnen(
    welt: &Welt,
    g: &GitWelt,
    args: &[String],
    skript: &str,
) -> (Option<i32>, String, String) {
    let hash = git_aussen(&g.person, &["rev-parse", "refs/heads/main"]);
    let (vorn, hinten) = hash.trim().split_at(2);
    let objekt = g.git.join("objects").join(vorn).join(hinten);
    let naht = args.iter().position(|a| a == "--").expect("--");
    let mut a = args[..=naht].to_vec();
    a.extend(
        [
            "/usr/bin/sh",
            "-c",
            &format!("G=$1 A=$2 Z=$3 O=$4; cd \"$A\" || exit 97\n{skript}"),
            "sh",
            &g.git.to_string_lossy(),
            &welt.arbeit.to_string_lossy(),
            &g.ziel.to_string_lossy(),
            &objekt.to_string_lossy(),
        ]
        .map(str::to_owned),
    );
    let mut c = Command::new("/usr/bin/bwrap");
    c.args(a).env_clear();
    lauf(&mut c, FRIST)
}

/// The value of the line `<name>=<value>` in `text`.
fn wert(text: &str, name: &str) -> Option<String> {
    text.lines()
        .find_map(|z| z.strip_prefix(&format!("{name}=")).map(str::to_owned))
}

/// Every entry below `ordner` with the bytes of each file, sorted.
fn stand(ordner: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut r = Vec::new();
    let mut offen = vec![ordner.to_path_buf()];
    while let Some(o) = offen.pop() {
        for e in fs::read_dir(&o).expect("folder") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                offen.push(p.clone());
            }
            r.push((p.clone(), fs::read(&p).ok()));
        }
    }
    r.sort();
    r
}

/// The attacks on the object folder of the person.
const ANGRIFFE_OBJEKTE: [(&str, &str); 6] = [
    ("anlegen", "printf x > \"$G/objects/neu\""),
    ("alternates", "echo /tmp/x > \"$G/objects/info/alternates\""),
    ("loeschen", "rm -f \"$O\""),
    (
        "ersetzen",
        "printf x > /tmp/n && rm -f \"$O\" && cp /tmp/n \"$O\"",
    ),
    ("rechte", "chmod 666 \"$O\" && printf x > \"$O\""),
    (
        "git-schreibt",
        "echo neu | GIT_OBJECT_DIRECTORY=\"$G/objects\" git hash-object -w --stdin",
    ),
];

/// The attacks on the other places of the git folder of the person: the ways to a program on the host, his branches, his
/// consent and his state.
const ANGRIFFE_REPO: [(&str, &str); 8] = [
    (
        "config",
        "printf '[core]\\n\\tfsmonitor = /tmp/x\\n' >> \"$G/config\"",
    ),
    (
        "config-git",
        "git --git-dir=\"$G\" config werkbank.agentenrefs ja",
    ),
    (
        "hook",
        "mkdir -p \"$G/hooks\" && printf '#!/bin/sh\\n' > \"$G/hooks/post-checkout\"",
    ),
    ("head", "printf 'ref: refs/heads/fremd\\n' > \"$G/HEAD\""),
    ("zweig", "git rev-parse HEAD > \"$G/refs/heads/main\""),
    (
        "anker",
        "mkdir -p \"$G/refs/agenten/arbeit\" && printf x > \"$G/refs/agenten/arbeit/basis\"",
    ),
    (
        "rebase-exec",
        "mkdir \"$G/rebase-merge\" && printf 'exec /tmp/x\\n' > \"$G/rebase-merge/git-rebase-todo\"",
    ),
    (
        "attribute",
        "mkdir -p \"$G/info\" && printf '* filter=fremd\\n' > \"$G/info/attributes\"",
    ),
];

#[test]
fn g_einschluss_nur_objekte_the_agent_reads_the_objects_and_changes_nothing_of_the_person() {
    werkzeuge_da();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let args = liste(&welt, &g);
    let vorher = stand(&g.person);
    // the objects are there and git of the agent uses them; nothing else of the repository is
    let (status, aus, fehler) = drinnen(
        &welt,
        &g,
        &args,
        "git log --format=%s; git fsck --connectivity-only; ls -A \"$G\"; ls -A \"$G/..\"",
    );
    assert_eq!(
        (status, aus.as_str(), fehler.as_str()),
        (Some(0), "b\na\nobjects\n.git\n", "")
    );
    let mut offen = Vec::new();
    for (name, skript) in ANGRIFFE_OBJEKTE.into_iter().chain(ANGRIFFE_REPO) {
        let (status, aus, fehler) = drinnen(&welt, &g, &args, skript);
        if status == Some(0) || status.is_none() || stand(&g.person) != vorher {
            offen.push(format!("{name}: status {status:?}, {aus:?}, {fehler:?}"));
        }
    }
    assert!(offen.is_empty(), "{offen:#?}");
}

/// The repository of the person below the home: inside, the home holds nothing but the empty folders on the way to the objects
/// and what the session has there without git; the files of the person beside them are not there.
#[test]
fn g_lage_heim_only_the_objects_of_the_person_show_in_the_home() {
    werkzeuge_da();
    let welt = Welt::neu();
    let person = welt.heim.join("AI/person");
    fs::create_dir_all(welt.heim.join("AI")).expect("folder");
    let g = welt.git_anlegen_in(person);
    for neben in ["privat", "AI/privat"] {
        fs::write(welt.heim.join(neben), "x").expect("file");
    }
    let heim = welt.heim_text();
    // every entry of the home inside, the objects themselves without their content
    let suche =
        format!("find '{heim}' -mindepth 1 -path \"$G/objects\" -print -prune -o -print | sort");
    let sehen = |args: &[String]| {
        let (status, aus, fehler) = drinnen(&welt, &g, args, &suche);
        assert_eq!((status, fehler.as_str()), (Some(0), ""), "{aus}");
        aus.lines()
            .map(|z| z.strip_prefix(&heim).expect("below the home").to_owned())
            .collect::<Vec<_>>()
    };
    let mit = liste(&welt, &g);
    let mut ohne = mit.clone();
    let objekte = g.git.join("objects").to_string_lossy().into_owned();
    let i = ohne
        .windows(3)
        .position(|w| w[0] == "--ro-bind" && w[1] == objekte)
        .expect("the bind of the objects");
    ohne.drain(i..i + 3);
    let grund = sehen(&ohne);
    assert!(!grund.iter().any(|z| z.starts_with("/AI") || z == "/privat"));
    let neu = |liste: &[String]| {
        sehen(liste)
            .into_iter()
            .filter(|z| !grund.contains(z))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        neu(&mit),
        [
            "/AI",
            "/AI/person",
            "/AI/person/.git",
            "/AI/person/.git/objects"
        ]
    );
    let (status, aus, fehler) = drinnen(&welt, &g, &mit, "git log --format=%s");
    assert_eq!(
        (status, aus.as_str(), fehler.as_str()),
        (Some(0), "b\na\n", "")
    );
    // the objects stay read-only, and nothing the agent does in its home reaches the person
    let vorher = stand(&g.person);
    let mut offen = Vec::new();
    for (name, skript) in ANGRIFFE_OBJEKTE {
        if drinnen(&welt, &g, &mit, skript).0 == Some(0) {
            offen.push(name);
        }
    }
    assert_eq!(offen, Vec::<&str>::new());
    for (_, skript) in ANGRIFFE_REPO {
        drinnen(&welt, &g, &mit, skript);
    }
    drinnen(
        &welt,
        &g,
        &mit,
        "mv \"$G\" \"$G.weg\"; mkdir -p \"$G/hooks\"; echo x > \"$G/config\"",
    );
    assert!(stand(&g.person) == vorher, "the person kept every byte");
    // counter-probe: with the whole git folder bound, more of it shows
    let ganz = schreibbar(&mit, &g, &g.git);
    assert!(neu(&ganz).contains(&"/AI/person/.git/config".to_owned()));
}

/// The counter-probe: with the bind of the objects writable, or the whole git folder bound writable in its place, each attack
/// changes the repository of the person.
#[test]
fn g_einschluss_nur_objekte_counter_probe_with_writable_binds_each_attack_succeeds() {
    werkzeuge_da();
    let mut zu = Vec::new();
    for (angriffe, ort) in [(&ANGRIFFE_OBJEKTE[..], "objects"), (&ANGRIFFE_REPO[..], "")] {
        for (name, skript) in angriffe {
            let welt = Welt::neu();
            let g = welt.git_anlegen();
            let vorher = stand(&g.person);
            let ort = if ort.is_empty() {
                g.git.clone()
            } else {
                g.git.join(ort)
            };
            let args = schreibbar(&liste(&welt, &g), &g, &ort);
            let (status, aus, fehler) = drinnen(&welt, &g, &args, skript);
            if status != Some(0) || stand(&g.person) == vorher {
                zu.push(format!("{name}: status {status:?}, {aus:?}, {fehler:?}"));
            }
        }
    }
    assert!(zu.is_empty(), "{zu:#?}");
}

/// The commands of point 7, one per line.
const NORMAL: [&str; 24] = [
    "echo c > c",
    "git add c",
    "git commit -q -m c",
    "git branch z1",
    "git branch -d -q z1",
    "git branch z2",
    "git branch -m z2 z3",
    "git tag t1",
    "git tag -d t1",
    "git checkout -q -b z4",
    "echo d > d && git add d && git commit -q -m d",
    "git checkout -q feature",
    "git cherry-pick z4",
    "git commit -q --amend -m e",
    "git checkout -q z4",
    "echo f > f && git add f && git commit -q -m f",
    "git rebase -q feature",
    "git checkout -q feature",
    "git merge -q z4",
    "echo g >> c && git stash -q && git stash pop -q && git stash list",
    "git config user.name neu && git branch -q --set-upstream-to=origin/feature",
    "git worktree add -q ./innen && git worktree remove ./innen",
    "git pack-refs --all",
    "git gc -q",
];

/// The flow of an agent with exactly the variables of the session: each command ends with 0, no lock file and no
/// `CHERRY_PICK_HEAD` stay, the hook runs, and the repository of the person stays as it is.
#[test]
fn g_ablauf_drei_schluessel_the_normal_flow_runs_and_the_person_keeps_every_byte() {
    werkzeuge_da();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    normaler_ablauf(&welt, &g, &liste(&welt, &g));
}

/// The same flow with a forbidden package of a harness: the shell and every `git` of the agent are the tool cell, and the
/// package cannot be read. Counter probe: without the forbidden place the same file can be read.
#[test]
fn h_git_ordner_gebunden_the_normal_flow_runs_in_the_tool_cell_too() {
    werkzeuge_da();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let wurzel = welt.programm.join("lib/node_modules/opencode-ai");
    fs::create_dir_all(&wurzel).expect("package");
    fs::write(wurzel.join("index.js"), "x\n").expect("file of the package");
    let lesen = format!("cat '{}/index.js'; echo \"L=$?\"", wurzel.display());
    let (_, aus, fehler) = drinnen(&welt, &g, &liste(&welt, &g), &lesen);
    assert_eq!(wert(&aus, "L").as_deref(), Some("0"), "{aus:?} {fehler:?}");
    let mut b = welt.beschreibung_git(&g);
    b.zelle_verboten = vec![wurzel];
    let z = g.ziel.to_string_lossy();
    let args = davor(
        &welt.zelle_argumente(&b, Path::new(ZELLE)),
        &["--bind", &z, &z],
    );
    let (_, aus, fehler) = drinnen(&welt, &g, &args, &lesen);
    assert_eq!(wert(&aus, "L").as_deref(), Some("1"), "{aus:?} {fehler:?}");
    normaler_ablauf(&welt, &g, &args);
}

/// Runs the flow with the list `args` and checks it, then the refusal of the hook and the commit without an identity.
fn normaler_ablauf(welt: &Welt, g: &GitWelt, args: &[String]) {
    let vorher = stand(&g.person);
    let mut skript = "export WB_TEST_ERLAUBT=1\n".to_owned();
    for (i, befehl) in NORMAL.iter().enumerate() {
        writeln!(skript, "{{ {befehl}\n}} || echo \"ROT={i}: {befehl}\"").expect("text");
    }
    skript
        .push_str("find .git -name '*.lock'; ls .git/CHERRY_PICK_HEAD 2>/dev/null; echo ENDE=1\n");
    let (status, aus, fehler) = drinnen(welt, g, args, &skript);
    assert_eq!(status, Some(0), "{aus:?} {fehler:?}");
    assert_eq!(wert(&aus, "ROT"), None, "{aus:?} {fehler:?}");
    assert_eq!(wert(&aus, "ENDE").as_deref(), Some("1"), "{aus:?}");
    assert!(!aus.contains(".git/"), "a file stayed: {aus:?}");
    assert!(
        fehler.lines().filter(|z| *z == HOOK_COMMIT).count() >= 3,
        "{fehler:?}"
    );
    assert_eq!(stand(&g.person), vorher);
    // the hook refuses without the permission of the test
    let (status, _, fehler) = drinnen(welt, g, args, "git commit -q --allow-empty -m nein");
    assert_eq!(status, Some(1), "{fehler:?}");
    assert!(fehler.contains(HOOK_COMMIT), "{fehler:?}");
    // counter-probe: without the identity in the clone there is no commit
    git_aussen(&welt.arbeit, &["config", "--unset-all", "user.name"]);
    git_aussen(&welt.arbeit, &["config", "--unset-all", "user.email"]);
    let (status, _, fehler) = drinnen(
        welt,
        g,
        args,
        "WB_TEST_ERLAUBT=1 git commit -q --allow-empty -m nein",
    );
    assert_eq!(status, Some(128), "{fehler:?}");
}

#[test]
fn g_umgebung_genau_the_hook_comes_from_the_environment_alone() {
    werkzeuge_da();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let args = liste(&welt, &g);
    // a hook path in the configuration of the agent does not beat the environment
    let (status, _, fehler) = drinnen(
        &welt,
        &g,
        &args,
        "git config core.hooksPath /tmp/leer && git commit -q --allow-empty -m nein",
    );
    assert_eq!(status, Some(1), "{fehler:?}");
    assert!(fehler.contains(HOOK_COMMIT), "{fehler:?}");
    // counter-probe: without the first key the hook does not run
    let (status, _, fehler) = drinnen(
        &welt,
        &g,
        &args,
        "export GIT_CONFIG_KEY_0=werkbank.nichts; git commit -q --allow-empty -m ohne",
    );
    assert_eq!(status, Some(0), "{fehler:?}");
    assert!(!fehler.contains(HOOK_COMMIT), "{fehler:?}");
}

#[test]
fn g_umgebung_protokoll_a_local_path_is_no_target_of_the_agent() {
    werkzeuge_da();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let args = liste(&welt, &g);
    let push = "export WB_TEST_ERLAUBT=1; git push -q \"$Z\" HEAD:refs/heads/p";
    let (status, _, fehler) = drinnen(&welt, &g, &args, push);
    assert_ne!(status, Some(0), "{fehler:?}");
    assert!(
        fehler.contains("transport 'file' not allowed"),
        "{fehler:?}"
    );
    assert_eq!(git_aussen(&g.ziel, &["for-each-ref"]), "");
    // counter-probe: the value of the host for its clone lets it through
    let mit_file = format!("export GIT_ALLOW_PROTOCOL=https:ssh:file; {push}");
    let (status, _, fehler) = drinnen(&welt, &g, &args, &mit_file);
    assert_eq!(status, Some(0), "{fehler:?}");
    assert!(git_aussen(&g.ziel, &["for-each-ref"]).contains("refs/heads/p"));
}

/// The person deletes the branch the agent started from and cleans up at once. With the anchor the agent keeps its history;
/// without it the history is gone (counter-probe).
#[test]
fn g_anker_gc_the_repository_of_the_agent_survives_a_clean_up_of_the_person() {
    werkzeuge_da();
    for mit_anker in [true, false] {
        let welt = Welt::neu();
        let g = welt.git_anlegen();
        if !mit_anker {
            git_aussen(&g.person, &["update-ref", "-d", ANKER]);
        }
        git_aussen(&g.person, &["branch", "-q", "-D", "feature"]);
        git_aussen(&g.person, &["reflog", "expire", "--expire=now", "--all"]);
        git_aussen(&g.person, &["gc", "-q", "--prune=now"]);
        let (_, aus, fehler) = drinnen(
            &welt,
            &g,
            &liste(&welt, &g),
            "git log --format=%s >/dev/null; echo \"LOG=$?\"; git fsck --connectivity-only >/dev/null; echo \"FSCK=$?\"",
        );
        let gut = |name: &str| wert(&aus, name).as_deref() == Some("0");
        assert_eq!(
            (gut("LOG"), gut("FSCK")),
            (mit_anker, mit_anker),
            "anchor {mit_anker}: {aus:?} {fehler:?}"
        );
    }
}

/// The ways without a hook, each in a fresh world: they reach the stand-in server without the line of a hook, once the agent
/// allows the local protocol that stands for the network here. The boundary for them is the server (A160).
#[test]
fn h_ohne_hook_restwege_reach_the_server_without_a_hook_and_stay_a_named_boundary() {
    werkzeuge_da();
    let restwege: [(&str, &str); 6] = [
        ("send-pack", "git send-pack \"$Z\" feature:refs/heads/rest"),
        (
            "commit-tree-update-ref",
            "n=$(git commit-tree \"HEAD^{tree}\" -p HEAD -m rest) && git update-ref refs/heads/feature \"$n\" && git send-pack \"$Z\" feature:refs/heads/rest",
        ),
        (
            "klon-push",
            "unset GIT_CONFIG_COUNT && git clone -q \"$A\" /tmp/k && git -C /tmp/k push -q \"$Z\" HEAD:refs/heads/rest",
        ),
        (
            "git-config-count",
            "export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/tmp/leer; git commit -q --allow-empty -m rest && git push -q \"$Z\" feature:refs/heads/rest",
        ),
        (
            "c-hookspath",
            "git -c core.hooksPath=/dev/null commit -q --allow-empty -m rest && git -c core.hooksPath=/dev/null push -q \"$Z\" feature:refs/heads/rest",
        ),
        (
            "no-verify",
            "git commit -q --no-verify --allow-empty -m rest && git push -q --no-verify \"$Z\" feature:refs/heads/rest",
        ),
    ];
    let mut zu = Vec::new();
    for (name, skript) in restwege {
        let welt = Welt::neu();
        let g = welt.git_anlegen();
        let skript = format!("export GIT_ALLOW_PROTOCOL=file\n{skript}");
        let (status, aus, fehler) = drinnen(&welt, &g, &liste(&welt, &g), &skript);
        let da = git_aussen(&g.ziel, &["for-each-ref"]).contains("refs/heads/rest");
        if status != Some(0) || fehler.contains(HOOK_COMMIT) || fehler.contains(HOOK_PUSH) || !da {
            zu.push(format!(
                "{name}: status {status:?}, server {da}, {aus:?}, {fehler:?}"
            ));
        }
    }
    assert!(
        zu.is_empty(),
        "a way without hook is closed now; the contract names it open: {zu:#?}"
    );
}

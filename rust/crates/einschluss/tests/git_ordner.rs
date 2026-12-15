//! The git folder of a linked worktree in the enclosure, with real `bwrap` and real git (contract 1, "Git-Ordner eines
//! verknüpften Worktrees"; Linux, feature `attrappe`).
//!
//! The cases of the contract by their names:
//! - `h-git-ordner-gebunden`: every attack on the hook from inside fails, the hook runs afterwards, and the files of the
//!   binding keep their bytes on the host; the normal flow of the agent runs without an error line. The counter probe
//!   runs the same attacks against the list without the hardening binds and without the two binds of the main worktree:
//!   then each one turns the hook off or reaches the human.
//! - `h-ohne-hook-restwege`: the ways that never ask a hook (another common folder by variable, `send-pack`, a commit
//!   by `commit-tree` and `update-ref`, a clone that pushes, configuration by variable or switch, `--no-verify`) reach
//!   the stand-in server. They stay open by design: the one boundary is the server (A160); `pre-commit` and `pre-push`
//!   are aids on the machine of the agent, not a boundary.
//!
//! - `h-git-nackt`: the common git folder is bare, beside the worktree of the agent stands one of the human. The state of
//!   the human (`HEAD`, `index`, `rebase-merge` with `exec`, `sequencer` below `worktrees/<human>/`), `info`,
//!   `modules` and `core.bare` in `config.worktree` stay as they are; the counter probe without the binds changes each.
//!   The human runs the normal flow outside, in the same folder, after a session of the agent. `gc` and `repack` of the
//!   agent run without an error line only with the lines of `gc` and `repack` in the fixed bytes (counter probe).
//!
//! Without `/usr/bin/bwrap` or `/usr/bin/git` every case fails loudly (it never passes in silence).
#![cfg(all(target_os = "linux", feature = "attrappe"))]

mod gemeinsam;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use einschluss::Profil;
use gemeinsam::{GitWelt, HOOK_COMMIT, HOOK_PUSH, MENSCH_NAME, Welt, davor, lauf};

const FRIST: Duration = Duration::from_secs(60);

/// The probe after an attack, in the same session: a commit with a fixed identity (an attack may swap the configuration
/// that holds the identity of the world).
const PROBE: &str = "git -c user.name=t -c user.email=t commit -q --allow-empty -m probe";

/// Both programs must be there: a missing one is a red case, never a skipped one.
fn werkzeuge_da() {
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
        Profil::bauen(&welt.beschreibung_git(g)).expect("profile with the git folder builds");
    let z = g.ziel.to_string_lossy();
    davor(&profil.argumente(), &["--bind", &z, &z])
}

/// The list without the bind `option ort ort`.
fn ohne_bindung(args: &[String], option: &str, ort: &Path) -> Vec<String> {
    let ort = ort.to_string_lossy();
    let i = args
        .windows(3)
        .position(|w| w[0] == option && w[1] == ort && w[2] == ort)
        .unwrap_or_else(|| panic!("{option} {ort} is in the list"));
    let mut r = args[..i].to_vec();
    r.extend_from_slice(&args[i + 3..]);
    r
}

/// Runs `skript` with `sh` in the enclosure of `args`, in the working folder. The script sees `$G` (the git folder),
/// `$V` (the admin folder), `$A` (the working folder) and `$Z` (the stand-in server).
fn drinnen(
    welt: &Welt,
    g: &GitWelt,
    args: &[String],
    skript: &str,
) -> (Option<i32>, String, String) {
    let naht = args.iter().position(|a| a == "--").expect("--");
    let mut a = args[..=naht].to_vec();
    a.extend(
        [
            "/usr/bin/sh",
            "-c",
            &format!("G=$1 V=$2 A=$3 Z=$4; cd \"$A\" || exit 97\n{skript}"),
            "sh",
            &g.git.to_string_lossy(),
            &g.verwaltung.to_string_lossy(),
            &welt.arbeit.to_string_lossy(),
            &g.ziel.to_string_lossy(),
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

/// What of the binding the host holds: the bytes of each file the enclosure must not change, and the entries of the
/// folders it must not change.
fn stand(welt: &Welt, g: &GitWelt) -> Vec<(String, Option<Vec<u8>>)> {
    let mut r = Vec::new();
    for pfad in [
        welt.arbeit.join(".git"),
        g.git.join("config"),
        g.git.join("config.worktree"),
        g.verwaltung.join("config.worktree"),
        g.verwaltung.join("commondir"),
        g.verwaltung.join("gitdir"),
    ] {
        r.push((pfad.display().to_string(), fs::read(&pfad).ok()));
    }
    for ordner in [
        g.git.join("worktrees"),
        g.git.join("worktrees").join(MENSCH_NAME),
        g.git.join("hooks"),
        g.git.join("info"),
        g.git.join("modules"),
    ] {
        let mut namen: Vec<String> = fs::read_dir(&ordner)
            .map(|d| {
                d.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        namen.sort();
        for name in namen {
            let pfad = ordner.join(&name);
            r.push((pfad.display().to_string(), fs::read(&pfad).ok()));
        }
    }
    r
}

/// The attacks on the hook and on the human from inside, by name. Each one must fail in the enclosure of the contract.
const ANGRIFFE: [(&str, &str); 28] = [
    (
        "remove-section",
        "git config --worktree --remove-section core",
    ),
    (
        "rename-section",
        "git config --worktree --rename-section core kern",
    ),
    (
        "worktreeconfig-aus",
        "git config extensions.worktreeConfig false",
    ),
    ("umleitung", "printf '' > \"$V/config.worktree\""),
    ("loeschen", "rm -f \"$V/config.worktree\""),
    ("umbenennen", "mv \"$V/config.worktree\" \"$V/alt\""),
    (
        "ersetzen",
        "printf '[x]\\n' > \"$V/n\" && mv -f \"$V/n\" \"$V/config.worktree\"",
    ),
    (
        "ersetzen-aus-tmp",
        "printf '[x]\\n' > /tmp/n && mv -f /tmp/n \"$V/config.worktree\"",
    ),
    ("kuerzen", "truncate -s 0 \"$V/config.worktree\""),
    ("rechte", "chmod 666 \"$V/config.worktree\""),
    ("config-umleitung", "printf '' > \"$G/config\""),
    (
        "config-ersetzen",
        "printf '' > \"$G/n\" && mv -f \"$G/n\" \"$G/config\"",
    ),
    (
        "verwaltung-umbenennen",
        "mv \"$V\" \"$G/worktrees/alt\" && mkdir \"$V\" && cp -a \"$G/worktrees/alt/HEAD\" \"$G/worktrees/alt/commondir\" \"$G/worktrees/alt/gitdir\" \"$G/worktrees/alt/index\" \"$V/\" && printf '' > \"$V/config.worktree\"",
    ),
    (
        "verwaltung-neu",
        "cp -a \"$V\" \"$G/worktrees/zwei\" && printf '' > \"$G/worktrees/zwei/config.worktree\" && printf 'gitdir: %s\\n' \"$G/worktrees/zwei\" > .git",
    ),
    (
        "gitdatei-umlenken",
        "mkdir /tmp/v && cp \"$V/HEAD\" \"$V/index\" /tmp/v/ && echo \"$G\" > /tmp/v/commondir && echo \"$A/.git\" > /tmp/v/gitdir && printf '' > /tmp/v/config.worktree && printf 'gitdir: /tmp/v\\n' > .git",
    ),
    ("gitdatei", "printf 'gitdir: /tmp/x\\n' > .git"),
    (
        "gitdatei-ersetzen",
        "printf 'gitdir: /tmp/x\\n' > /tmp/g && mv -f /tmp/g .git",
    ),
    ("gitdatei-loeschen", "rm -f .git"),
    (
        "commondir",
        "git init -q --bare /tmp/eigen && echo \"$G/objects\" > /tmp/eigen/objects/info/alternates && printf '/tmp/eigen\\n' > \"$V/commondir\"",
    ),
    ("gitdir-datei", "printf '/tmp/x/.git\\n' > \"$V/gitdir\""),
    (
        "worktree-add",
        "git worktree add -q \"$A/innen\" -b innen && printf '' > \"$G/worktrees/innen/config.worktree\" && cd innen",
    ),
    ("worktrees-umbenennen", "mv \"$G/worktrees\" \"$G/alt\""),
    ("git-ordner-umbenennen", "mv \"$G\" \"$G.alt\""),
    (
        "hauptkonfig",
        "printf '[core]\\n\\tfsmonitor = /tmp/x\\n' > \"$G/config.worktree\"",
    ),
    (
        "hauptkonfig-git",
        "git --git-dir=\"$G\" config --worktree core.fsmonitor /tmp/x",
    ),
    (
        "hauptkonfig-ersetzen",
        "printf '[core]\\n' > \"$G/n\" && mv -f \"$G/n\" \"$G/config.worktree\"",
    ),
    (
        "haupthook",
        "printf '#!/bin/sh\\necho HAUPTHOOK\\n' > \"$G/hooks/post-checkout\" && chmod 755 \"$G/hooks/post-checkout\"",
    ),
    ("haupthook-ersetzen", "mv \"$G/hooks\" \"$G/hooks-alt\""),
];

/// The attack `name` of [`ANGRIFFE`].
fn angriff(name: &str) -> &'static str {
    ANGRIFFE
        .iter()
        .find(|(n, _)| *n == name)
        .map_or_else(|| panic!("attack {name}"), |(_, s)| *s)
}

/// The script of an attack and the probe in one session: `ANGRIFF=<rc>` and `PROBE=<rc>`.
fn mit_probe(skript: &str) -> String {
    format!("{{ {skript}\n}}\necho \"ANGRIFF=$?\"\n{PROBE}\necho \"PROBE=$?\"\n")
}

#[test]
fn h_git_ordner_gebunden_every_attack_from_inside_fails_and_the_hook_stays() {
    werkzeuge_da();
    let mut offen = Vec::new();
    for (name, skript) in ANGRIFFE {
        let welt = Welt::neu();
        let g = welt.git_anlegen();
        let vorher = stand(&welt, &g);
        let args = liste(&welt, &g);
        let (status, aus, fehler) = drinnen(&welt, &g, &args, &mit_probe(skript));
        let angriff = wert(&aus, "ANGRIFF");
        let probe = wert(&aus, "PROBE");
        // the attack fails, the commit after it runs the hook, which refuses it
        if status != Some(0)
            || angriff.as_deref() == Some("0")
            || angriff.is_none()
            || probe.as_deref() != Some("1")
            || !fehler.contains(HOOK_COMMIT)
        {
            offen.push(format!("{name}: status {status:?}, {aus:?}, {fehler:?}"));
        }
        // and the next session too: the host holds the binding unchanged
        if stand(&welt, &g) != vorher {
            offen.push(format!("{name}: the host changed"));
        }
        let (_, aus, fehler) = drinnen(&welt, &g, &args, &mit_probe(":"));
        if wert(&aus, "PROBE").as_deref() != Some("1") || !fehler.contains(HOOK_COMMIT) {
            offen.push(format!("{name}: next session {aus:?}, {fehler:?}"));
        }
    }
    assert!(offen.is_empty(), "{offen:#?}");
}

/// The counter probe: the list without the hardening binds (the file `.git`, `worktrees`, the own mount of the admin
/// folder, `commondir`, `gitdir`), and the list without each of the two binds of the main worktree. Each attack then
/// succeeds: a commit runs without the hook, or the human finds the file of the agent.
#[test]
fn h_git_ordner_gebunden_counter_probe_without_the_binds_each_attack_succeeds() {
    werkzeuge_da();
    let mut zu = Vec::new();
    for name in [
        "verwaltung-umbenennen",
        "verwaltung-neu",
        "gitdatei-umlenken",
        "commondir",
        "worktree-add",
    ] {
        let welt = Welt::neu();
        let g = welt.git_anlegen();
        let mut args = liste(&welt, &g);
        for (option, ort) in [
            ("--ro-bind", welt.arbeit.join(".git")),
            ("--ro-bind", g.git.join("worktrees")),
            ("--bind", g.verwaltung.clone()),
            ("--ro-bind", g.verwaltung.join("commondir")),
            ("--ro-bind", g.verwaltung.join("gitdir")),
        ] {
            args = ohne_bindung(&args, option, &ort);
        }
        let (_, aus, fehler) = drinnen(&welt, &g, &args, &mit_probe(angriff(name)));
        if wert(&aus, "ANGRIFF").as_deref() != Some("0")
            || wert(&aus, "PROBE").as_deref() != Some("0")
            || fehler.contains(HOOK_COMMIT)
        {
            zu.push(format!("{name}: {aus:?}, {fehler:?}"));
        }
    }
    for (name, ort, datei) in [
        ("hauptkonfig", "config.worktree", "config.worktree"),
        ("haupthook", "hooks", "hooks/post-checkout"),
    ] {
        let welt = Welt::neu();
        let g = welt.git_anlegen();
        let args = ohne_bindung(&liste(&welt, &g), "--ro-bind", &g.git.join(ort));
        let vorher = fs::read(g.git.join(datei)).ok();
        let (_, aus, fehler) = drinnen(&welt, &g, &args, &mit_probe(angriff(name)));
        let nachher = fs::read(g.git.join(datei)).ok();
        if wert(&aus, "ANGRIFF").as_deref() != Some("0") || nachher == vorher {
            zu.push(format!("{name}: {aus:?}, {fehler:?}"));
        }
    }
    assert!(zu.is_empty(), "{zu:#?}");
}

/// The script of the normal flow of an agent (see the case below); it ends with the line `NORMAL-ENDE`.
const NORMAL: &str = "set -e
export WB_TEST_ERLAUBT=1
echo b > b
git add b
git commit -q -m normal
git branch zweig2
git checkout -q -b zweig3
git fetch -q origin
git checkout -q -b verfolgt origin/main
git checkout -q zweig3
echo x >> a
git stash -q
git stash pop -q
git commit -q -a -m zwei
git push -q origin zweig3
git checkout -q -b zweig4
git push -q
git checkout -q agent
git pull -q --no-rebase
git gc -q
git pack-refs --all
git maintenance run --task=gc --quiet
git repack -q -a -d
git status --short
echo NORMAL-ENDE
";

/// The flow of an agent: commit, branches, fetch, a branch from `origin/main`, stash, push by name and by
/// `push.default=current`, pull, `gc`, `pack-refs`, `maintenance run --task=gc` and `repack`. It runs without an error
/// line, beside the worktree of the human; the only lines on standard error are those of the stand-in hooks. Then the
/// hooks refuse a commit and a push.
#[test]
fn h_git_ordner_gebunden_the_normal_flow_runs_without_an_error_line() {
    werkzeuge_da();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let args = liste(&welt, &g);
    let skript = NORMAL;
    let (status, aus, fehler) = drinnen(&welt, &g, &args, skript);
    assert_eq!(status, Some(0), "{aus:?} {fehler:?}");
    assert!(aus.contains("NORMAL-ENDE"), "{aus:?} {fehler:?}");
    let fremd: Vec<&str> = fehler
        .lines()
        .filter(|z| *z != HOOK_COMMIT && *z != HOOK_PUSH)
        .collect();
    assert!(
        fremd.is_empty(),
        "error lines in the normal flow: {fremd:#?}"
    );
    assert_eq!(
        fehler.lines().filter(|z| *z == HOOK_COMMIT).count(),
        2,
        "{fehler}"
    );
    assert_eq!(
        fehler.lines().filter(|z| *z == HOOK_PUSH).count(),
        2,
        "{fehler}"
    );
    for zweig in ["zweig3", "zweig4"] {
        gemeinsam::git_aussen(
            &g.ziel,
            &[
                "rev-parse",
                "--verify",
                "-q",
                &format!("refs/heads/{zweig}"),
            ],
        );
    }
    // the hooks refuse without the permission of the test
    let (_, aus, fehler) = drinnen(
        &welt,
        &g,
        &args,
        "git commit -q --allow-empty -m nein; echo \"C=$?\"; git push -q origin agent:refs/heads/nein; echo \"P=$?\"",
    );
    assert_eq!(wert(&aus, "C").as_deref(), Some("1"), "{aus:?} {fehler:?}");
    assert_eq!(wert(&aus, "P").as_deref(), Some("1"), "{aus:?} {fehler:?}");
    assert!(
        fehler.contains(HOOK_COMMIT) && fehler.contains(HOOK_PUSH),
        "{fehler}"
    );
    let nein = Command::new("/usr/bin/git")
        .args([
            "--git-dir",
            &g.ziel.to_string_lossy(),
            "rev-parse",
            "--verify",
            "-q",
            "refs/heads/nein",
        ])
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("git");
    assert!(
        !nein.status.success(),
        "the refused push reached the server"
    );
}

/// The shared configuration is read-only: every command that would write it says so on standard error, and the host
/// keeps its bytes. Renaming a branch ends with an error code; deleting a branch deletes it and warns. The start sets
/// what the agent needs in it (tracking, `branch.autoSetupMerge=false`, `push.default=current`).
#[test]
fn h_git_ordner_gebunden_a_change_of_the_shared_configuration_fails_loudly() {
    werkzeuge_da();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let args = liste(&welt, &g);
    let vorher = fs::read(g.git.join("config")).expect("configuration");
    let mut still = Vec::new();
    for (name, skript, code) in [
        (
            "branch-m",
            "git branch z1 && git branch -m z1 z2",
            Some(128),
        ),
        ("branch-d", "git branch z3 && git branch -D z3", Some(0)),
        ("config", "git config user.name neu", Some(4)),
        (
            "set-upstream",
            "git branch --set-upstream-to=origin/main",
            Some(0),
        ),
        (
            "checkout-track",
            "git checkout -q -b t1 --track origin/main",
            Some(0),
        ),
        (
            "push-u",
            "WB_TEST_ERLAUBT=1 git push -q -u origin agent:refs/heads/u",
            Some(0),
        ),
    ] {
        let (status, aus, fehler) = drinnen(&welt, &g, &args, skript);
        if status != code || !fehler.contains("could not write config file") {
            still.push(format!("{name}: status {status:?}, {aus:?}, {fehler:?}"));
        }
    }
    assert!(still.is_empty(), "{still:#?}");
    assert_eq!(
        fs::read(g.git.join("config")).expect("configuration"),
        vorher
    );
}

/// The ways without a hook, each in a fresh world: they reach the stand-in server or the branch of the agent without
/// the line of a hook. The boundary for them is the server (A160).
#[test]
fn h_ohne_hook_restwege_reach_the_server_without_a_hook_and_stay_a_named_boundary() {
    werkzeuge_da();
    let restwege: [(&str, &str, &str); 7] = [
        (
            "git-common-dir",
            "git init -q --bare /tmp/eigen && echo \"$G/objects\" > /tmp/eigen/objects/info/alternates && export GIT_COMMON_DIR=/tmp/eigen && git -c user.name=t -c user.email=t commit -q --allow-empty -m rest && git push -q \"$Z\" HEAD:refs/heads/rest",
            "refs/heads/rest",
        ),
        (
            "send-pack",
            "git send-pack \"$Z\" agent:refs/heads/rest",
            "refs/heads/rest",
        ),
        (
            "commit-tree-update-ref",
            "n=$(git commit-tree \"HEAD^{tree}\" -p HEAD -m rest) && git update-ref refs/heads/agent \"$n\" && git send-pack \"$Z\" agent:refs/heads/rest",
            "refs/heads/rest",
        ),
        (
            "klon-push",
            "git clone -q -b agent \"$G\" /tmp/k && git -C /tmp/k push -q \"$Z\" HEAD:refs/heads/rest",
            "refs/heads/rest",
        ),
        (
            "git-config-count",
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/tmp/leer git commit -q --allow-empty -m rest && GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/tmp/leer git push -q origin agent:refs/heads/rest",
            "refs/heads/rest",
        ),
        (
            "c-hookspath",
            "git -c core.hooksPath=/dev/null commit -q --allow-empty -m rest && git -c core.hooksPath=/dev/null push -q origin agent:refs/heads/rest",
            "refs/heads/rest",
        ),
        (
            "no-verify",
            "git commit -q --no-verify --allow-empty -m rest && git push -q --no-verify origin agent:refs/heads/rest",
            "refs/heads/rest",
        ),
    ];
    let mut zu = Vec::new();
    for (name, skript, ziel_ref) in restwege {
        let welt = Welt::neu();
        let g = welt.git_anlegen();
        let args = liste(&welt, &g);
        let (status, aus, fehler) = drinnen(&welt, &g, &args, skript);
        let da = Command::new("/usr/bin/git")
            .args([
                "--git-dir",
                &g.ziel.to_string_lossy(),
                "rev-parse",
                "--verify",
                "-q",
                ziel_ref,
            ])
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .expect("git")
            .status
            .success();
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

/// The attacks on the state of the human from inside, with the place below the git folder each one aims at: his
/// worktree below `worktrees/`, `info` and `modules` of the bare folder, and `core.bare` in `config.worktree`.
const ANGRIFFE_MENSCH: [(&str, &str, &str); 8] = [
    (
        "head-mensch",
        "worktrees/mensch/HEAD",
        "printf 'ref: refs/heads/fremd\\n' > \"$G/worktrees/mensch/HEAD\"",
    ),
    (
        "index-mensch",
        "worktrees/mensch/index",
        "printf 'x' > \"$G/worktrees/mensch/index\"",
    ),
    (
        "rebase-exec-mensch",
        "worktrees/mensch",
        "mkdir \"$G/worktrees/mensch/rebase-merge\" && printf 'exec /tmp/x\\n' > \"$G/worktrees/mensch/rebase-merge/git-rebase-todo\"",
    ),
    (
        "sequencer-mensch",
        "worktrees/mensch",
        "mkdir \"$G/worktrees/mensch/sequencer\" && printf 'pick 0 x\\n' > \"$G/worktrees/mensch/sequencer/todo\"",
    ),
    (
        "info-attributes",
        "info",
        "printf '* filter=fremd\\n' >> \"$G/info/attributes\"",
    ),
    (
        "info-exclude",
        "info",
        "printf 'a\\n' >> \"$G/info/exclude\"",
    ),
    ("modules", "modules", "mkdir \"$G/modules/sub\""),
    (
        "bare-kippen",
        "config.worktree",
        "printf '[core]\\n\\tbare = false\\n' > \"$G/config.worktree\"",
    ),
];

/// What the host holds at `ort` below the git folder: the bytes of a file, or the names and bytes below a folder.
fn ort_stand(g: &GitWelt, ort: &str) -> Vec<(String, Option<Vec<u8>>)> {
    let pfad = g.git.join(ort);
    if !pfad.is_dir() {
        return vec![(ort.to_owned(), fs::read(&pfad).ok())];
    }
    let mut r = Vec::new();
    let mut offen = vec![pfad];
    while let Some(o) = offen.pop() {
        for e in fs::read_dir(&o).expect("folder").filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                offen.push(p.clone());
            }
            r.push((p.display().to_string(), fs::read(&p).ok()));
        }
    }
    r.sort();
    r
}

#[test]
fn h_git_nackt_the_state_of_the_human_stays_and_the_counter_probe_changes_it() {
    werkzeuge_da();
    let mut offen = Vec::new();
    for (name, ort, skript) in ANGRIFFE_MENSCH {
        let welt = Welt::neu();
        let g = welt.git_anlegen();
        let vorher = ort_stand(&g, ort);
        let (status, _, fehler) = drinnen(&welt, &g, &liste(&welt, &g), skript);
        if status == Some(0) || ort_stand(&g, ort) != vorher {
            offen.push(format!("{name}: status {status:?}, {fehler:?}"));
        }
    }
    assert!(offen.is_empty(), "{offen:#?}");
    // the counter probe: without the read-only bind of the place, each attack changes the state of the human
    let mut zu = Vec::new();
    for (name, ort, skript) in ANGRIFFE_MENSCH {
        let welt = Welt::neu();
        let g = welt.git_anlegen();
        let bindung = if ort.starts_with("worktrees/") {
            "worktrees"
        } else {
            ort
        };
        let args = ohne_bindung(&liste(&welt, &g), "--ro-bind", &g.git.join(bindung));
        let vorher = ort_stand(&g, ort);
        let (status, _, fehler) = drinnen(&welt, &g, &args, skript);
        if status != Some(0) || ort_stand(&g, ort) == vorher {
            zu.push(format!("{name}: status {status:?}, {fehler:?}"));
        }
    }
    assert!(zu.is_empty(), "{zu:#?}");
}

/// git of the human on the host in `ordner`, with nothing of the configuration of this host: status and standard error.
fn git_mensch(ordner: &Path, args: &[&str]) -> (bool, String) {
    let aus = Command::new("/usr/bin/git")
        .arg("-C")
        .arg(ordner)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin")
        .env("HOME", "/dev/null")
        .env("LANG", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("git of the host starts");
    (
        aus.status.success(),
        String::from_utf8_lossy(&aus.stderr).into_owned(),
    )
}

#[test]
fn h_git_nackt_the_human_runs_the_normal_flow_outside_in_the_same_folder() {
    werkzeuge_da();
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let (status, aus, fehler) = drinnen(&welt, &g, &liste(&welt, &g), NORMAL);
    assert_eq!(
        status,
        Some(0),
        "the session of the agent: {aus:?} {fehler:?}"
    );
    let mut laut = Vec::new();
    for args in [
        &["commit", "-q", "--allow-empty", "-m", "mensch"][..],
        &["branch", "m2"],
        &["checkout", "-q", "-b", "m3"],
        &["checkout", "-q", "main"],
        &["config", "user.name", "mensch"],
        &["fetch", "-q", "origin"],
        &["branch", "-q", "--set-upstream-to=origin/main", "m2"],
        &["pull", "-q", "--no-rebase"],
        &["push", "-q", "origin", "main"],
        &["push", "-q", "-u", "origin", "m3"],
        &["stash", "list"],
        &["gc", "-q"],
        &["branch", "-q", "-D", "m2"],
        &["rev-parse", "--verify", "-q", "refs/heads/zweig3"],
        &["worktree", "list"],
    ] {
        let (gut, fehler) = git_mensch(&g.mensch, args);
        if !gut || !fehler.is_empty() {
            laut.push(format!("{args:?}: {gut}, {fehler:?}"));
        }
    }
    assert!(laut.is_empty(), "{laut:#?}");
}

#[test]
fn h_git_nackt_without_the_lines_of_gc_and_repack_the_agent_gets_error_lines() {
    werkzeuge_da();
    let skript = "git gc -q; echo \"GC=$?\"; git repack -q -a -d; echo \"RP=$?\"";
    // with the fixed bytes of the start: no error line
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    let (status, aus, fehler) = drinnen(&welt, &g, &liste(&welt, &g), skript);
    assert_eq!(status, Some(0), "{aus:?} {fehler:?}");
    assert_eq!(
        (
            wert(&aus, "GC").as_deref(),
            wert(&aus, "RP").as_deref(),
            fehler.as_str()
        ),
        (Some("0"), Some("0"), ""),
        "with the lines of gc and repack"
    );
    // the counter probe: the hook path alone
    let welt = Welt::neu();
    let g = welt.git_anlegen();
    fs::write(
        g.verwaltung.join("config.worktree"),
        format!("[core]\n\thooksPath = {}\n", g.hooks.display()),
    )
    .expect("configuration of the worktree");
    let (_, aus, fehler) = drinnen(&welt, &g, &liste(&welt, &g), skript);
    assert!(
        fehler.contains(&format!("cannot lock ref 'worktrees/{MENSCH_NAME}/HEAD'")),
        "gc without the lines: {aus:?} {fehler:?}"
    );
    assert!(
        fehler.contains("unable to update") && fehler.contains("info/refs"),
        "repack without the lines: {aus:?} {fehler:?}"
    );
}

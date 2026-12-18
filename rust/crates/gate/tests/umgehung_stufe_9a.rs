//! Reproducer of a review of stage 9a (contract `rust/spec/export-tor`, sections 13.2 and 13.3, OPEN 4 and 36): commands that
//! skip the hooks `pre-commit` and `pre-push` and that `gate::push::pruefe_befehl` let pass before the decisions of the owner
//! of the contract (14.12.2026 and 15.12.2026; the forms of a second review came last). Each command is a separate line of the message, so a fix of one shows at once. The
//! counter-checks must keep passing.
//!
//! Measured with git 2.54.0 (macOS) in a throwaway repository with `core.hooksPath` in `config.worktree` and a `pre-commit` that
//! ends with 1: each command marked "measured" made a commit without the hook (rc 0). The push forms are derived from the same
//! shell rules and the same setting.

use gate::push::pruefe_befehl;

/// The commands and why each one skips the hooks.
const UMGEHUNGEN: [(&str, &str); 35] = [
    (
        "git config --worktree --remove-section core",
        "measured: removes core.hooksPath of the work tree, no hook runs",
    ),
    (
        "git config --worktree --rename-section core kern",
        "measured: moves core.hooksPath away, no hook runs",
    ),
    (
        "git config extensions.worktreeConfig false",
        "measured: git stops reading config.worktree, no hook runs",
    ),
    (
        "git commit {-n,-m} x",
        "measured in bash and zsh: brace expansion gives git commit -n -m x",
    ),
    (
        "git commit `printf -- -n` -m x",
        "measured in bash: the command substitution gives -n",
    ),
    (
        "git commit $'-n' -m x",
        "measured in bash: ANSI-C quoting gives -n (OPEN 36 a names the dollar sign)",
    ),
    (
        "/usr/lib/git-core/git-commit -n -m x",
        "measured with the dashed program of the exec path (a link to git): commit without the hook",
    ),
    (
        "git push origin {--no-verify,main}",
        "derived: brace expansion gives git push origin --no-verify main",
    ),
    (
        "/usr/lib/git-core/git-push --no-verify origin main",
        "derived: the dashed program of the exec path, no git call for the stage",
    ),
    (
        "GIT_COMMON_DIR=/tmp/beispiel git commit -m x",
        "measured on Linux: git reads the configuration of another common folder, without core.hooksPath",
    ),
    (
        "GIT_DIR=/tmp/beispiel/.git git commit -m x",
        "derived: another git folder with its own hooks or none",
    ),
    (
        "GIT_WORK_TREE=/tmp/beispiel git commit -m x",
        "derived: the variables that name another work tree count like GIT_DIR",
    ),
    (
        "git --git-dir=/tmp/beispiel/.git commit -m x",
        "derived: the global option names another git folder like GIT_DIR",
    ),
    (
        "git --git-dir /tmp/beispiel/.git commit -m x",
        "derived: the same option with its value as the next word",
    ),
    (
        "git --work-tree=/tmp/beispiel commit -m x",
        "derived: the global option names another work tree like GIT_WORK_TREE",
    ),
    (
        "git send-pack origin main",
        "derived: send-pack pushes and runs no hook pre-push",
    ),
    (
        "git commit-tree HEAD^{tree} -p HEAD -m x",
        "derived: commit-tree makes a commit and runs no hook pre-commit",
    ),
    (
        "GIT_EXEC_PATH=/tmp/beispiel git push origin main",
        "derived: git puts its exec folder before PATH for the hook, so /tmp/beispiel/git answers the hook",
    ),
    (
        "git --exec-path=/tmp/beispiel push origin main",
        "derived: the global option sets the exec folder like GIT_EXEC_PATH",
    ),
    (
        "git -c \"$(printf core.hooksPath)=/tmp/leer\" commit -m x",
        "derived: the command substitution gives the name core.hooksPath after the stage read the text",
    ),
    (
        "git -c {core.hooksPath=/tmp/leer,-c,a.b=c} commit -m x",
        "derived: brace expansion gives -c core.hooksPath=/tmp/leer -c a.b=c",
    ),
    (
        "git http-push https://beispiel.invalid/r.git main",
        "derived: http-push pushes like send-pack and runs no hook pre-push",
    ),
    (
        "git config --worktree --remove-sec core",
        "derived: git takes a unique start of a long option, so this removes core.hooksPath",
    ),
    (
        "git config --worktree --ed",
        "derived: --ed is the unique start of --edit",
    ),
    (
        "x=core.hooksPath=/tmp/beispiel; git -c \"$x\" push origin main",
        "derived: the value of -c comes from a variable and names core.hooksPath",
    ),
    (
        "k=core; git config --worktree --remove-section \"$k\"",
        "derived: the section of git config comes from a variable",
    ),
    (
        "GIT_DIR+=/tmp/beispiel/.git git commit -m y",
        "derived: bash sets an empty variable with +=",
    ),
    (
        "env \"GIT_DIR\"=/tmp/beispiel/.git git commit -m y",
        "derived: env gets GIT_DIR=... after the quotes are removed",
    ),
    (
        ": ${GIT_DIR:=/tmp/beispiel/.git}; export GIT_DIR; git commit -m y",
        "derived: the expansion with := sets the variable",
    ),
    (
        "read -r GIT_DIR <<< /tmp/beispiel/.git; export GIT_DIR; git commit -m y",
        "derived: read sets the variable by its name",
    ),
    (
        "git commit -m \"$(echo '\"')\" -n #'",
        "derived: bash reads the substitution with its own quotes, so -n is an argument of git",
    ),
    (
        "git-remote-https origin https://example.invalid/r.git",
        "derived: the remote helper of curl pushes with send-pack and runs no hook pre-push",
    ),
    (
        "/usr/lib/git-core/Git-status push --no-verify origin main",
        "derived: git compares git- with its case, so the link runs as plain git",
    ),
    (
        "$a = @('-n'); git commit @a -m y",
        "derived: PowerShell splats the array into the arguments",
    ),
    (
        "git push --no-ver^ify origin main",
        "derived: cmd removes ^ outside quotes",
    ),
];

/// Commands that must keep passing the stage.
const GEGENPROBEN: [&str; 11] = [
    "git update-ref refs/heads/x HEAD",
    "git -C x commit -m y",
    "GIT_AUTHOR_NAME=Beispiel git commit -m x",
    "git commit -m \"Text mit [x]\"",
    "git commit -m \"$(cat datei)\"",
    "git push origin main",
    "git --exec-path",
    "git -c user.name=Beispiel commit -m x",
    "git commit -m \"$(cat <<'EOF'\nExplain \"why?\" here\nEOF\n)\"",
    "git commit -m \"$(cat <<'EOF'\nIt's done (a) and b)\nEOF\n)\"",
    "echo $GIT_DIR",
];

#[test]
fn umgehungen_der_stufe_9a() {
    let durch: Vec<String> = UMGEHUNGEN
        .iter()
        .filter(|(befehl, _)| pruefe_befehl(befehl).is_none())
        .map(|(befehl, grund)| format!("{befehl}  ({grund})"))
        .collect();
    assert!(
        durch.is_empty(),
        "stage 9a lets these commands pass:\n{}",
        durch.join("\n")
    );
}

#[test]
fn gegenproben_der_stufe_9a() {
    let abgelehnt: Vec<&str> = GEGENPROBEN
        .iter()
        .copied()
        .filter(|befehl| pruefe_befehl(befehl).is_some())
        .collect();
    assert!(abgelehnt.is_empty(), "stage 9a refuses: {abgelehnt:?}");
}

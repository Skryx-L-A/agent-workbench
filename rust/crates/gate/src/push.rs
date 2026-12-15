//! The push stage of the gate (contract `rust/spec/export-tor/README.md`, section 13.2): one pure function over the text of a
//! shell command. It reads no clock, no environment and no file, and its time is linear in the length of the text.
//!
//! The text is split into words as a POSIX shell would: white space separates, `'…'` and `"…"` group, `\` protects the next
//! character, and `;`, `&`, `|`, `(`, `)` and the end of a line separate commands. A word with quotes is split and checked
//! again, down to depth 3. A git call is a word whose last path part is `git` or `git.exe` (any case); the words after it are
//! its arguments.

use std::borrow::Cow;

/// A code of the push stage. The order of the variants is the rank: the first one wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    /// Rank 1, `gate.push_git_config_env`: `GIT_CONFIG` at the start of a name, in any command.
    GitConfigEnv,
    /// Rank 2, `gate.push_hookpfad`: a git call that sets `core.hooksPath`, `include.path` or `includeIf.<…>.path`.
    Hookpfad,
    /// Rank 3, `gate.push_no_verify`: `git push` with `--no-verify` or a start of it with at least 8 characters.
    NoVerify,
    /// Rank 4, `gate.push_unklar`: a push or a git call the stage cannot read safely.
    Unklar,
    /// Rank 5, `gate.commit_no_verify`: `git commit` with `--no-verify`, a start of it with at least 8 characters, or `-n`
    /// alone or in a bundle of short options (git then skips the hook `pre-commit`).
    CommitNoVerify,
}

impl Code {
    /// The name of the code, for example `gate.push_no_verify`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Code::GitConfigEnv => "gate.push_git_config_env",
            Code::Hookpfad => "gate.push_hookpfad",
            Code::NoVerify => "gate.push_no_verify",
            Code::Unklar => "gate.push_unklar",
            Code::CommitNoVerify => "gate.commit_no_verify",
        }
    }

    /// The fixed reason (ASCII, no part of the command).
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Code::GitConfigEnv => "GIT_CONFIG im Befehl",
            Code::Hookpfad => "Hookpfad im Aufruf ueberschrieben",
            Code::NoVerify => "Push ohne Hooks",
            Code::Unklar => "Push nicht sicher lesbar",
            Code::CommitNoVerify => "Commit ohne Hooks",
        }
    }
}

/// The deepest level of splitting: the command itself is depth 1, a word in quotes inside it depth 2, and so on.
const TIEFE: u8 = 3;

/// The known global options of git that take the next word as their value.
const MIT_WERT: [&str; 4] = ["-C", "--git-dir", "--work-tree", "--namespace"];

/// The known global options of git without a value.
const OHNE_WERT: [&str; 12] = [
    "-p",
    "-P",
    "--no-pager",
    "--paginate",
    "--bare",
    "--no-replace-objects",
    "--literal-pathspecs",
    "--glob-pathspecs",
    "--noglob-pathspecs",
    "--icase-pathspecs",
    "--no-optional-locks",
    "--exec-path",
];

/// The known global options in the form `<name>=<wert>`.
const MIT_GLEICH: [&str; 4] = ["--git-dir=", "--work-tree=", "--namespace=", "--exec-path="];

/// The known commands of git: the commands of `git --list-cmds=main,nohelpers` of git 2.54, the commands of the groups of
/// `git help -a` that this list lacks on that system, and `lfs` and `flow`. Sorted, for the binary search.
const UNTERBEFEHLE: [&str; 177] = [
    "add",
    "am",
    "annotate",
    "apply",
    "archimport",
    "archive",
    "backfill",
    "bisect",
    "blame",
    "branch",
    "bugreport",
    "bundle",
    "cat-file",
    "check-attr",
    "check-ignore",
    "check-mailmap",
    "check-ref-format",
    "checkout",
    "checkout-index",
    "cherry",
    "cherry-pick",
    "citool",
    "clean",
    "clone",
    "column",
    "commit",
    "commit-graph",
    "commit-tree",
    "config",
    "count-objects",
    "credential",
    "credential-cache",
    "credential-osxkeychain",
    "credential-store",
    "cvsexportcommit",
    "cvsimport",
    "cvsserver",
    "daemon",
    "describe",
    "diagnose",
    "diff",
    "diff-files",
    "diff-index",
    "diff-pairs",
    "diff-tree",
    "difftool",
    "fast-export",
    "fast-import",
    "fetch",
    "fetch-pack",
    "filter-branch",
    "flow",
    "fmt-merge-msg",
    "for-each-ref",
    "for-each-repo",
    "format-patch",
    "fsck",
    "fsck-objects",
    "gc",
    "get-tar-commit-id",
    "gitk",
    "gitweb",
    "grep",
    "gui",
    "hash-object",
    "help",
    "history",
    "hook",
    "http-backend",
    "http-fetch",
    "http-push",
    "imap-send",
    "index-pack",
    "init",
    "init-db",
    "instaweb",
    "interpret-trailers",
    "last-modified",
    "lfs",
    "log",
    "ls-files",
    "ls-remote",
    "ls-tree",
    "mailinfo",
    "mailsplit",
    "maintenance",
    "merge",
    "merge-base",
    "merge-file",
    "merge-index",
    "merge-octopus",
    "merge-one-file",
    "merge-ours",
    "merge-recursive",
    "merge-recursive-ours",
    "merge-recursive-theirs",
    "merge-resolve",
    "merge-subtree",
    "merge-tree",
    "mergetool",
    "mktag",
    "mktree",
    "multi-pack-index",
    "mv",
    "name-rev",
    "notes",
    "p4",
    "pack-objects",
    "pack-redundant",
    "pack-refs",
    "patch-id",
    "pickaxe",
    "prune",
    "prune-packed",
    "pull",
    "push",
    "quiltimport",
    "range-diff",
    "read-tree",
    "rebase",
    "receive-pack",
    "reflog",
    "refs",
    "remote",
    "remote-ext",
    "remote-fd",
    "remote-ftp",
    "remote-ftps",
    "remote-http",
    "remote-https",
    "repack",
    "replace",
    "replay",
    "repo",
    "request-pull",
    "rerere",
    "reset",
    "restore",
    "rev-list",
    "rev-parse",
    "revert",
    "rm",
    "scalar",
    "send-email",
    "send-pack",
    "shell",
    "shortlog",
    "show",
    "show-branch",
    "show-index",
    "show-ref",
    "sparse-checkout",
    "stage",
    "stash",
    "status",
    "stripspace",
    "submodule",
    "subtree",
    "svn",
    "switch",
    "symbolic-ref",
    "tag",
    "unpack-file",
    "unpack-objects",
    "update-index",
    "update-ref",
    "update-server-info",
    "upload-archive",
    "upload-pack",
    "var",
    "verify-commit",
    "verify-pack",
    "verify-tag",
    "version",
    "whatchanged",
    "worktree",
    "write-tree",
];

/// One word of a command after the shell rules, and whether any part of it stood in quotes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wort<'a> {
    /// The text. It borrows from the command while it is one piece of it, so most words cost no copy.
    text: Cow<'a, str>,
    /// The text with every `\` outside quotes kept: a Windows path such as `C:\Git\cmd\git.exe` stays a git call. `None`
    /// while no `\` stood outside quotes; the raw text is then `text`.
    roh: Option<String>,
    zitiert: bool,
}

/// The commands of a text, and whether a quote or a `\` at the end stayed open.
#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
struct Zerlegt<'a> {
    befehle: Vec<Vec<Wort<'a>>>,
    offen: bool,
}

/// Splits `text` into commands of words (section 13.2). An open quote takes the rest of the text into its word and sets `offen`.
#[cfg(test)]
fn zerlegen(text: &str) -> Zerlegt<'_> {
    let mut befehle = Vec::new();
    let offen = zerlegen_mit(text, &mut |befehl| befehle.push(befehl.to_vec()));
    Zerlegt { befehle, offen }
}

/// Where [`zerlegen_mit`] stands: outside quotes, inside `'…'` or `"…"`, or right after a `\` outside or inside `"…"`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lage {
    Frei,
    Einfach,
    Doppelt,
    NachRueckstrich,
    DoppeltNachRueckstrich,
}

/// [`zerlegen`] one command at a time: `je_befehl` gets the words of each command as it ends, so 8 MiB of text never stand
/// in memory as words at once. Returns `offen`.
///
/// The loop walks the bytes once and never jumps back. All bytes with a meaning are ASCII, so a piece between two of them
/// ends on a character border; a word takes each piece whole, and borrows it while it is the only one.
fn zerlegen_mit<'a>(text: &'a str, je_befehl: &mut dyn FnMut(&[Wort<'a>])) -> bool {
    let mut befehl: Vec<Wort<'a>> = Vec::new();
    // Whether the last word of `befehl` still grows. A word stands in `befehl` from its first piece on, so it never moves.
    let mut im_wort = false;
    let mut lage = Lage::Frei;
    // The start of the piece that the word has not taken yet.
    let mut anfang = 0;
    for (i, &c) in text.as_bytes().iter().enumerate() {
        match lage {
            Lage::Frei => match c {
                b' ' | b'\t' | b'\r' => {
                    anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                    im_wort = false;
                    anfang = i + 1;
                }
                b'\n' | b';' | b'&' | b'|' | b'(' | b')' => {
                    anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                    im_wort = false;
                    if !befehl.is_empty() {
                        je_befehl(&befehl);
                        befehl.clear();
                    }
                    anfang = i + 1;
                }
                b'\'' | b'"' => {
                    anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                    wachsend(&mut befehl, &mut im_wort).zitiert = true;
                    lage = if c == b'"' {
                        Lage::Doppelt
                    } else {
                        Lage::Einfach
                    };
                    anfang = i + 1;
                }
                b'\\' => {
                    anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                    lage = Lage::NachRueckstrich;
                    anfang = i + 1;
                }
                _ => {}
            },
            Lage::Einfach if c == b'\'' => {
                anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                lage = Lage::Frei;
                anfang = i + 1;
            }
            Lage::Doppelt if c == b'"' => {
                anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                lage = Lage::Frei;
                anfang = i + 1;
            }
            Lage::Doppelt if c == b'\\' => {
                anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                lage = Lage::DoppeltNachRueckstrich;
                anfang = i + 1;
            }
            Lage::Einfach | Lage::Doppelt => {}
            // The protected character starts the next piece; outside quotes the raw text keeps the `\` before it.
            Lage::NachRueckstrich => {
                let w = wachsend(&mut befehl, &mut im_wort);
                w.roh.get_or_insert_with(|| w.text.to_string()).push('\\');
                lage = Lage::Frei;
            }
            // Inside `"…"` the `\` goes only before `"`, `\`, `$` and `` ` ``; before any other character it stays.
            Lage::DoppeltNachRueckstrich => {
                if !matches!(c, b'"' | b'\\' | b'$' | b'`') {
                    anfang = i - 1;
                }
                lage = Lage::Doppelt;
            }
        }
    }
    anhaengen(&mut befehl, &mut im_wort, &text[anfang..]);
    if !befehl.is_empty() {
        je_befehl(&befehl);
    }
    lage != Lage::Frei
}

/// The growing word, the last one of `befehl`; a missing one starts empty.
fn wachsend<'a, 'b>(befehl: &'b mut Vec<Wort<'a>>, im_wort: &mut bool) -> &'b mut Wort<'a> {
    if !*im_wort {
        befehl.push(Wort::neu());
        *im_wort = true;
    }
    let letztes = befehl.len() - 1;
    &mut befehl[letztes]
}

/// Appends a piece of the command to the growing word; a piece that is not empty starts a missing word.
fn anhaengen<'a>(befehl: &mut Vec<Wort<'a>>, im_wort: &mut bool, teil: &'a str) {
    if !teil.is_empty() {
        wachsend(befehl, im_wort).stueck(teil);
    }
}

impl<'a> Wort<'a> {
    fn neu() -> Wort<'a> {
        Wort {
            text: Cow::Borrowed(""),
            roh: None,
            zitiert: false,
        }
    }

    /// Appends a piece of the command: the first piece is borrowed, a later one makes the text its own.
    fn stueck(&mut self, teil: &'a str) {
        if self.text.is_empty() {
            self.text = Cow::Borrowed(teil);
        } else {
            self.text.to_mut().push_str(teil);
        }
        if let Some(roh) = &mut self.roh {
            roh.push_str(teil);
        }
    }
}

/// The higher rank of two results.
fn hoeher(a: Option<Code>, b: Option<Code>) -> Option<Code> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, None) => a,
        (None, b) => b,
    }
}

/// Rank 1: `GIT_CONFIG` in any case at the start of a name (no letter, digit or `_` before it).
/// The search starts at each `_`, the fourth character of the name, which the standard library finds fast.
fn git_config_env(text: &str) -> bool {
    let b = text.as_bytes();
    text.match_indices('_').any(|(u, _)| {
        u >= 3
            && b.get(u - 3..u + 7)
                .is_some_and(|w| w.eq_ignore_ascii_case(b"GIT_CONFIG"))
            && (u == 3 || !(b[u - 4].is_ascii_alphanumeric() || b[u - 4] == b'_'))
    })
}

/// Whether `text` holds `push` in any case.
fn enthaelt_push(text: &str) -> bool {
    text.as_bytes()
        .windows(4)
        .any(|w| w.eq_ignore_ascii_case(b"push"))
}

/// A git call: the last path part of the word is `git` or `git.exe`, in any case.
fn ist_git(wort: &str) -> bool {
    let b = wort.as_bytes();
    if !matches!(b.last(), Some(b't' | b'T' | b'e' | b'E')) {
        return false;
    }
    // Neither name holds `/` or `\`: the word ends with the name, and before it stands a separator or nothing.
    let endet = |name: &[u8]| {
        b.len() >= name.len()
            && b[b.len() - name.len()..].eq_ignore_ascii_case(name)
            && (b.len() == name.len() || matches!(b[b.len() - name.len() - 1], b'/' | b'\\'))
    };
    endet(b"git") || endet(b"git.exe")
}

/// A name of a setting that moves the hooks: `core.hooksPath`, `include.path` or `includeIf.<…>.path`, in any case.
fn hookpfad_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("core.hookspath")
        || name.eq_ignore_ascii_case("include.path")
        || (name
            .as_bytes()
            .get(..10)
            .is_some_and(|a| a.eq_ignore_ascii_case(b"includeif."))
            && name
                .rsplit_once('.')
                .is_some_and(|(_, l)| l.eq_ignore_ascii_case("path")))
}

/// The value of `-c` or `--config-env`: `<name>=…`.
fn setzt_hookpfad(wert: &str) -> Option<Code> {
    let name = wert.split('=').next().unwrap_or(wert);
    hookpfad_name(name).then_some(Code::Hookpfad)
}

/// An argument of `git push` that git reads as `--no-verify`: a start of it with at least 8 characters.
fn ist_no_verify(arg: &str) -> bool {
    arg.len() >= 8 && "--no-verify".starts_with(arg)
}

/// The short options of `git commit` that take a value: the rest of their bundle, else the next word.
const COMMIT_WERT_KURZ: &[u8] = b"CFcmt";

/// The short options of `git commit` with an optional value, which can only stand in their bundle: the rest of it.
const COMMIT_WERT_IM_BUENDEL: &[u8] = b"Su";

/// The long options of `git commit` that take the next word as their value (written out; an abbreviation is no value option
/// here, so a word after it still counts, fail closed).
const COMMIT_WERT_LANG: [&str; 12] = [
    "--author",
    "--cleanup",
    "--date",
    "--file",
    "--fixup",
    "--message",
    "--pathspec-from-file",
    "--reedit-message",
    "--reuse-message",
    "--squash",
    "--template",
    "--trailer",
];

/// Rank 5 for the arguments of `git commit` (`args` after the word `commit`): an argument that git reads as `--no-verify`, or
/// `-n` alone or in a bundle such as `-an` or `-nm`. A value of an option is no option (`-m -n`, `-mn`), and after `--` every
/// word is a path.
fn commit_ohne_hooks<'a>(mut args: impl Iterator<Item = &'a str>) -> bool {
    while let Some(arg) = args.next() {
        if arg == "--" {
            return false;
        }
        if ist_no_verify(arg) {
            return true;
        }
        if COMMIT_WERT_LANG.contains(&arg) {
            args.next();
            continue;
        }
        let Some(buendel) = arg.strip_prefix('-').filter(|b| !b.starts_with('-')) else {
            continue;
        };
        for (i, c) in buendel.bytes().enumerate() {
            if c == b'n' {
                return true;
            }
            if COMMIT_WERT_IM_BUENDEL.contains(&c) {
                break;
            }
            if COMMIT_WERT_KURZ.contains(&c) {
                if i + 1 == buendel.len() {
                    args.next();
                }
                break;
            }
        }
    }
    false
}

/// Ranks 2 to 5 for one git call; `args` are the words after the word of git.
fn git_aufruf(args: &[Wort]) -> Option<Code> {
    let mut it = args.iter().map(|w| &*w.text);
    let mut ergebnis = None;
    let unterbefehl = loop {
        let Some(t) = it.next() else {
            return ergebnis;
        };
        if !t.starts_with('-') {
            break t;
        }
        if MIT_WERT.contains(&t) {
            it.next();
        } else if t == "-c" || t == "--config-env" {
            let Some(wert) = it.next() else {
                return ergebnis;
            };
            ergebnis = hoeher(ergebnis, setzt_hookpfad(wert));
        } else if let Some(wert) = t.strip_prefix("--config-env=") {
            ergebnis = hoeher(ergebnis, setzt_hookpfad(wert));
        } else if !(OHNE_WERT.contains(&t) || MIT_GLEICH.iter().any(|p| t.starts_with(p))) {
            return hoeher(ergebnis, Some(Code::Unklar));
        }
    };
    if UNTERBEFEHLE.binary_search(&unterbefehl).is_err() {
        return hoeher(ergebnis, Some(Code::Unklar));
    }
    match unterbefehl {
        "config" => {
            if it.any(hookpfad_name) {
                ergebnis = hoeher(ergebnis, Some(Code::Hookpfad));
            }
        }
        "commit" => {
            if commit_ohne_hooks(it) {
                ergebnis = hoeher(ergebnis, Some(Code::CommitNoVerify));
            }
        }
        "push" => {
            for arg in it {
                if ist_no_verify(arg) {
                    ergebnis = hoeher(ergebnis, Some(Code::NoVerify));
                } else if arg.contains(['$', '`', '%']) {
                    ergebnis = hoeher(ergebnis, Some(Code::Unklar));
                }
            }
        }
        _ => {}
    }
    ergebnis
}

/// Ranks 2 to 5 for a text at depth `tiefe`.
fn ab_rang_2(text: &str, tiefe: u8) -> Option<Code> {
    let mut ergebnis = None;
    let offen = zerlegen_mit(text, &mut |befehl| {
        for (i, wort) in befehl.iter().enumerate() {
            if ist_git(&wort.text) || wort.roh.as_deref().is_some_and(ist_git) {
                ergebnis = hoeher(ergebnis, git_aufruf(&befehl[i + 1..]));
            }
            if wort.zitiert {
                let innen = if tiefe < TIEFE {
                    ab_rang_2(&wort.text, tiefe + 1)
                } else {
                    enthaelt_push(&wort.text).then_some(Code::Unklar)
                };
                ergebnis = hoeher(ergebnis, innen);
            }
        }
    });
    if offen && enthaelt_push(text) {
        ergebnis = hoeher(ergebnis, Some(Code::Unklar));
    }
    ergebnis
}

/// The push stage over the command of a call of the class `shell`. `None`: the gate goes on with its stage 10.
#[must_use]
pub fn pruefe_befehl(befehl: &str) -> Option<Code> {
    if git_config_env(befehl) {
        return Some(Code::GitConfigEnv);
    }
    ab_rang_2(befehl, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(b: &str) -> Option<Code> {
        pruefe_befehl(b)
    }

    fn w(text: &str, zitiert: bool) -> Wort<'_> {
        Wort {
            text: Cow::Borrowed(text),
            roh: None,
            zitiert,
        }
    }

    fn r<'a>(text: &'a str, roh: &str) -> Wort<'a> {
        Wort {
            text: Cow::Borrowed(text),
            roh: Some(roh.to_owned()),
            zitiert: false,
        }
    }

    #[test]
    fn namen_und_gruende() {
        let zeilen = [
            (
                Code::GitConfigEnv,
                "gate.push_git_config_env",
                "GIT_CONFIG im Befehl",
            ),
            (
                Code::Hookpfad,
                "gate.push_hookpfad",
                "Hookpfad im Aufruf ueberschrieben",
            ),
            (Code::NoVerify, "gate.push_no_verify", "Push ohne Hooks"),
            (Code::Unklar, "gate.push_unklar", "Push nicht sicher lesbar"),
            (
                Code::CommitNoVerify,
                "gate.commit_no_verify",
                "Commit ohne Hooks",
            ),
        ];
        for (code, name, grund) in zeilen {
            assert_eq!(code.name(), name);
            assert_eq!(code.grund(), grund);
            assert!(grund.is_ascii());
        }
        assert!(Code::GitConfigEnv < Code::Hookpfad);
        assert!(Code::Hookpfad < Code::NoVerify);
        assert!(Code::NoVerify < Code::Unklar);
        assert!(Code::Unklar < Code::CommitNoVerify);
    }

    #[test]
    fn unterbefehle_sortiert_ohne_doppel() {
        assert!(UNTERBEFEHLE.windows(2).all(|p| p[0] < p[1]));
        for u in [
            "push",
            "config",
            "lfs",
            "flow",
            "add",
            "write-tree",
            "status",
        ] {
            assert!(UNTERBEFEHLE.binary_search(&u).is_ok(), "{u}");
        }
    }

    #[test]
    fn zerlegen_wie_eine_shell() {
        let z = zerlegen("a  'b c'\t\"d\\\"e\" f\\ g; h|i&j(k)l\nm\r");
        assert!(!z.offen);
        assert_eq!(
            z.befehle,
            vec![
                vec![
                    w("a", false),
                    w("b c", true),
                    w("d\"e", true),
                    r("f g", "f\\ g")
                ],
                vec![w("h", false)],
                vec![w("i", false)],
                vec![w("j", false)],
                vec![w("k", false)],
                vec![w("l", false)],
                vec![w("m", false)],
            ]
        );
        assert_eq!(zerlegen("").befehle, Vec::<Vec<Wort>>::new());
        assert_eq!(zerlegen(" ;; ").befehle, Vec::<Vec<Wort>>::new());
        assert_eq!(zerlegen("''").befehle, vec![vec![w("", true)]]);
        assert_eq!(zerlegen("a'b'c").befehle, vec![vec![w("abc", true)]]);
    }

    #[test]
    fn doppelte_anfuehrung_und_rueckstrich() {
        let z = zerlegen(r#""\\ \$ \` \a""#);
        assert_eq!(z.befehle, vec![vec![w("\\ $ ` \\a", true)]]);
        assert!(!z.offen);
        assert_eq!(zerlegen("'a\\b'").befehle, vec![vec![w("a\\b", true)]]);
        assert_eq!(zerlegen("\\;x").befehle, vec![vec![r(";x", "\\;x")]]);
    }

    #[test]
    fn offene_texte() {
        for t in ["'a", "\"a", "\"a\\", "a\\", "a 'b c"] {
            assert!(zerlegen(t).offen, "{t}");
        }
        assert_eq!(
            zerlegen("a 'b c").befehle,
            vec![vec![w("a", false), w("b c", true)]]
        );
        assert!(!zerlegen("'a' \"b\" c\\d").offen);
    }

    #[test]
    fn rang_1_am_anfang_eines_namens() {
        for b in [
            "GIT_CONFIG_COUNT=1 git push",
            "git_config_nosystem=1 ls",
            "export Git_Config_Global=x",
            "$env:GIT_CONFIG_COUNT=1",
            "set GIT_CONFIG_SYSTEM=C:\\x.cfg",
            "GIT_CONFIG",
            "x=1;GIT_CONFIG=2",
            "echo é GIT_CONFIG",
            "a-GIT_CONFIG",
        ] {
            assert_eq!(p(b), Some(Code::GitConfigEnv), "{b}");
        }
        for b in [
            "MYGIT_CONFIG=1 ls",
            "XGIT_CONFIG",
            "_GIT_CONFIG=1",
            "1GIT_CONFIG",
            "GIT_CONFI",
            "GIT-CONFIG",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    #[test]
    fn rang_2_ueberschreibungen() {
        for b in [
            "git -c core.hooksPath=/tmp/leer push",
            "git -c CORE.HOOKSPATH=/tmp/leer status",
            "git -c core.hookspath status",
            "git --config-env=core.hooksPath=LEER push",
            "git --config-env core.hooksPath=LEER push",
            "git config core.hooksPath /tmp/leer",
            "git config --worktree --unset core.hooksPath",
            "git -c include.path=/tmp/x.cfg push",
            "git -c INCLUDE.PATH=/tmp/x.cfg push",
            "git -c includeIf.onbranch:main.path=/tmp/x.cfg push",
            "git -c includeif.x.PATH=/y log",
            "git -C sub -c core.hooksPath=x commit -m y",
            "git -c user.name=x -c core.hooksPath=y log",
            "git config include.path x",
            "/usr/bin/git -c core.hooksPath=x push",
            "C:\\Git\\cmd\\GIT.EXE -c core.hooksPath=x push",
        ] {
            assert_eq!(p(b), Some(Code::Hookpfad), "{b}");
        }
        for b in [
            "git -c core.hooksPathx=1 push origin x",
            "git -c core.hooks=1 status",
            "git -c include.paths=1 status",
            "git -c includeif.x.paths=1 status",
            "git -c xincludeif.x.path=1 status",
            "git config user.name x",
            "git log core.hooksPath",
            "git -c",
            "git --config-env",
            "git -c user.name=x",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    #[test]
    fn rang_3_no_verify() {
        for b in [
            "git push --no-verify",
            "git push origin main --no-verify",
            "git push --no-ver origin",
            "git push --no-veri",
            "git push '--no-verify'",
            "cd sub && git push --no-verify",
            "git status; git push --no-verify",
            "git status && git push --no-verify",
            "git -C sub push --no-verify",
            "git --git-dir=x --no-pager push --no-verify",
            "git --bare -p -P --paginate --no-replace-objects --literal-pathspecs --glob-pathspecs \
             --noglob-pathspecs --icase-pathspecs --no-optional-locks --exec-path push --no-verify",
            "git --git-dir x --work-tree y --namespace z --work-tree=a --namespace=b --exec-path=c push --no-verify",
            "sh -c 'git push --no-verify'",
            "echo git push --no-verify",
        ] {
            assert_eq!(p(b), Some(Code::NoVerify), "{b}");
        }
        for b in [
            "git push --no-ve",
            "git push --no-verify-x",
            "git push --verify",
            "git push -n",
            "git push --force-with-lease origin feature/x",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    #[test]
    fn rang_4_unklar() {
        for b in [
            "git push $ZIEL",
            "git push `cat ziel`",
            "git push %ZIEL%",
            "git $(echo push)",
            "x=--no-verify; git push $x",
            "git p",
            "git PUSH",
            "sh -c 'git push",
            "echo \"push",
            "git --frobnicate push",
            "git -cx push",
            "git -- push",
            "git push origin x\\",
        ] {
            assert_eq!(p(b), Some(Code::Unklar), "{b}");
        }
        for b in ["echo 'a", "ls x\\", "git", "git -C", "git --git-dir"] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    #[test]
    fn rang_5_commit_no_verify() {
        for b in [
            "git commit --no-verify",
            "git commit --no-verify -m Beispiel",
            "git commit -m Beispiel --no-verify",
            "git commit --no-verif -m Beispiel",
            "git commit --no-ver",
            "git commit -n",
            "git commit -n -m Beispiel",
            "git commit -m Beispiel -n",
            "git commit -an -m Beispiel",
            "git commit -anm Beispiel",
            "git commit -nm Beispiel",
            "git commit -mx -n",
            "git commit -m x -n",
            "git commit -C HEAD -n",
            "git commit -c HEAD -n",
            "git commit -F datei -n",
            "git commit -t vorlage -n",
            "git commit -S -n",
            "git commit -u -n",
            "git commit -qvn",
            "git commit --messag -n",
            "git commit --message=x -n",
            "git commit --amend -n",
            "git commit -n -- -m",
            "git -C sub commit -n",
            "git -c user.name=Beispiel commit --no-verify",
            "git --no-pager commit -n",
            "cd sub && git commit -n -m x",
            "git status; git commit --no-verify",
            "sh -c 'git commit -n -m x'",
            "git commit '-n'",
            "echo git commit -n",
        ] {
            assert_eq!(p(b), Some(Code::CommitNoVerify), "{b}");
        }
        for b in [
            "git commit",
            "git commit -m x",
            "git commit -m \"-n\"",
            "git commit -m -n",
            "git commit -mn",
            "git commit -am x",
            "git commit --amend",
            "git commit --amend --no-edit",
            "git commit -C -n",
            "git commit -c -n",
            "git commit -F -n",
            "git commit -t -n",
            "git commit -Sn",
            "git commit -un",
            "git commit -- -n",
            "git commit - x",
            "git commit --no-ve",
            "git commit --verify",
            "git commit --no-verify-x",
            "git commit --no-edit",
            "git log -n 3",
            "git log --no-verify",
            "git commit-tree -n",
            "git commit -m \"git status\"",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
        for lang in COMMIT_WERT_LANG {
            assert_eq!(p(&format!("git commit {lang} -n")), None, "{lang}");
            assert_eq!(
                p(&format!("git commit {lang} x -n")),
                Some(Code::CommitNoVerify),
                "{lang}"
            );
        }
    }

    #[test]
    fn erlaubte_befehle() {
        for b in [
            "git push",
            "git push origin feature/x",
            "git commit -m \"no-verify erklaert\"",
            "git log --grep push",
            "git config user.name Beispiel",
            "HOME=/tmp/beispiel git push origin main",
            "werkbank-mensch push origin main",
            "ls -la",
            "cat .gitignore",
            "",
            "github push --no-verify",
            "gitx push --no-verify",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    #[test]
    fn rangfolge() {
        assert_eq!(
            p("GIT_CONFIG_COUNT=0 git push --no-verify"),
            Some(Code::GitConfigEnv)
        );
        assert_eq!(
            p("git push --no-verify; git -c core.hooksPath=x log"),
            Some(Code::Hookpfad)
        );
        assert_eq!(
            p("git -c core.hooksPath=x push --no-verify $x"),
            Some(Code::Hookpfad)
        );
        assert_eq!(p("git push $x --no-verify"), Some(Code::NoVerify));
        assert_eq!(p("git push --no-verify $x"), Some(Code::NoVerify));
        assert_eq!(p("git p; git push --no-verify"), Some(Code::NoVerify));
        assert_eq!(
            p("git -c core.hooksPath=x --frobnicate push"),
            Some(Code::Hookpfad)
        );
        assert_eq!(p("git -c core.hooksPath=x p"), Some(Code::Hookpfad));
        assert_eq!(p("git push --no-verify 'a"), Some(Code::NoVerify));
        assert_eq!(p("git config core.hooksPath 'push"), Some(Code::Hookpfad));
        assert_eq!(p("git commit -n; git push $x"), Some(Code::Unklar));
        assert_eq!(
            p("git commit -n; git push --no-verify"),
            Some(Code::NoVerify)
        );
        assert_eq!(p("git -c core.hooksPath=x commit -n"), Some(Code::Hookpfad));
        assert_eq!(
            p("GIT_CONFIG_COUNT=0 git commit -n"),
            Some(Code::GitConfigEnv)
        );
    }

    #[test]
    fn tiefe_drei() {
        assert_eq!(p("sh -c 'git push --no-verify'"), Some(Code::NoVerify));
        assert_eq!(
            p("bash -c \"git -c core.hooksPath=/tmp/leer push\""),
            Some(Code::Hookpfad)
        );
        assert_eq!(p(r#"a "b 'git push --no-verify'""#), Some(Code::NoVerify));
        assert_eq!(
            p(r#"a "b 'c \"git push --no-verify\"'""#),
            Some(Code::Unklar)
        );
        assert_eq!(p(r#"a "b 'c \"git log\"'""#), None);
        // At depth 3 a bare word `push` is no git call; a quoted word beyond depth 3 that holds `push` is unclear.
        assert_eq!(p(r#"a "b 'c \"git status\" push'""#), None);
        assert_eq!(p(r#"a "b 'c \"git status push\"'""#), Some(Code::Unklar));
        assert_eq!(p("a 'b \"c\"'"), None);
    }

    #[test]
    fn hilfsfunktionen() {
        assert!(ist_git("git"));
        assert!(ist_git("GIT"));
        assert!(ist_git("/usr/bin/git"));
        assert!(ist_git("C:\\x\\git.exe"));
        assert!(ist_git("a/b\\Git.Exe"));
        assert!(!ist_git("git/x"));
        assert!(!ist_git("gitk"));
        assert!(!ist_git(""));
        assert!(enthaelt_push("xPuShx"));
        assert!(!enthaelt_push("pus"));
        assert_eq!(hoeher(None, None), None);
        assert_eq!(hoeher(Some(Code::Unklar), None), Some(Code::Unklar));
        assert_eq!(hoeher(None, Some(Code::NoVerify)), Some(Code::NoVerify));
        assert_eq!(
            hoeher(Some(Code::Unklar), Some(Code::Hookpfad)),
            Some(Code::Hookpfad)
        );
        assert_eq!(
            hoeher(Some(Code::Hookpfad), Some(Code::Unklar)),
            Some(Code::Hookpfad)
        );
        assert!(ist_no_verify("--no-ver"));
        assert!(!ist_no_verify("--no-ve"));
        assert!(!ist_no_verify("--no-verifyx"));
        assert_eq!(setzt_hookpfad("core.hooksPath"), Some(Code::Hookpfad));
        assert_eq!(setzt_hookpfad("a=core.hooksPath"), None);
    }

    /// Contract section 14, G4: 8 MiB of command text well inside the limit of 2000 ms of the gate (100 ms in an optimised build).
    /// The fastest of three runs counts, so that the load of other processes on the machine does not decide; the limit stays.
    #[test]
    fn grosser_text_in_der_frist() {
        let stueck = "git -c a.b=c log 'x \"y z\"' push; ";
        let text = stueck.repeat(8 * 1024 * 1024 / stueck.len());
        let grenze = if cfg!(debug_assertions) { 2000 } else { 100 };
        let mut ms = Vec::new();
        for _ in 0..3 {
            let start = std::time::Instant::now();
            assert_eq!(pruefe_befehl(&text), None);
            ms.push(start.elapsed().as_millis());
        }
        let schnellster = ms.iter().min().copied().unwrap_or(u128::MAX);
        assert!(schnellster < grenze, "{ms:?} ms");
    }
}

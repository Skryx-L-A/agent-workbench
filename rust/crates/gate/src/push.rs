//! The push stage of the gate (contract `rust/spec/export-tor/README.md`, section 13.2): one pure function over the text of a
//! shell command. It reads no clock, no environment and no file, and its time is linear in the length of the text.
//!
//! The text is split into words as a POSIX shell would: white space separates, `'…'` and `"…"` group, `\` protects the next
//! character, and `;`, `&`, `|`, `(`, `)` and the end of a line separate commands. A word with quotes is split and checked
//! again, down to depth 3. A git call is a word whose last path part is `git` or `git.exe` (any case); the words after it are
//! its arguments. A last path part `git-<unterbefehl>` (also with `.exe`) with a known subcommand is a git call of that
//! subcommand. A word remembers whether a character the shell expands stood outside quotes or `$` and `` ` `` inside `"…"`.

use std::borrow::Cow;

/// A code of the push stage. The order of the variants is the rank: the first one wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    /// Rank 1, `gate.push_git_config_env`: `GIT_CONFIG` at the start of a name, or a form that sets `GIT_DIR`,
    /// `GIT_COMMON_DIR`, `GIT_WORK_TREE` or `GIT_EXEC_PATH` (an assignment with `=`, `+=` or `:=`, also with quotes around the
    /// name, a builtin that sets a name such as `read` or `export`, and the forms of PowerShell), in any command; a git call
    /// with the global option `--git-dir` or `--work-tree`, or `--exec-path=` with a value.
    GitConfigEnv,
    /// Rank 2, `gate.push_hookpfad`: a git call that sets `core.hooksPath`, `include.path` or `includeIf.<…>.path`, names
    /// `extensions.worktreeConfig`, or a `git config` that removes, renames or edits their sections or writes a configuration
    /// file of the git folder (also with an abbreviated option), and a value of `-c` or `--config-env` or an argument of
    /// `git config` the shell expands, whose name is then not known.
    Hookpfad,
    /// Rank 3, `gate.push_no_verify`: `git push` with `--no-verify` or a start of it with at least 8 characters.
    NoVerify,
    /// Rank 4, `gate.push_unklar`: a push or a git call the stage cannot read safely, also a push with an argument the shell
    /// expands (`$`, `` ` ``, `%`, an array of PowerShell with `@`, and outside quotes `{`, `*`, `?`, `[`), and a mention of a
    /// name of rank 1 that is neither read nor unset.
    Unklar,
    /// Rank 5, `gate.commit_no_verify`: `git commit` with `--no-verify`, a start of it with at least 8 characters, or `-n`
    /// alone or in a bundle of short options (git then skips the hook `pre-commit`), or an argument the shell expands into an
    /// unknown word.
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
const MIT_GLEICH: [&str; 3] = ["--git-dir=", "--work-tree=", "--namespace="];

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
    /// A character the shell expands stood outside quotes and without `\` before it: `$`, `` ` ``, `{`, `*`, `?` or `[`. The
    /// word may then become another word or several (contract 13.2, ranks 4 and 5).
    frei: bool,
    /// `$` or `` ` `` stood inside `"…"` without `\` before it: the word stays one word, but its text is not known.
    doppelt: bool,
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
    zerlegen_als(text, Lesart::default())
}

/// [`zerlegen`] in the reading `art`.
#[cfg(test)]
fn zerlegen_als(text: &str, art: Lesart) -> Zerlegt<'_> {
    let mut befehle = Vec::new();
    let offen = zerlegen_mit(text, art, &mut |befehl, _| befehle.push(befehl.to_vec())).offen;
    Zerlegt { befehle, offen }
}

/// How [`zerlegen_mit`] reads a text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Lesart {
    /// Read `#` at the start of a word as a comment to the end of the line and `<<` as a here document, as bash does. The first
    /// reading takes both as plain characters; see [`Befund::bash_anders`].
    bash: bool,
    /// The text is the body of a here document: the shell reads it as data, unless a shell reads it again (`bash <<E`).
    rumpf: bool,
    /// The text stands in backticks: the shell that reads it again takes `\$`, `\\` and `` \` `` as `$`, `\` and `` ` ``.
    rueck: bool,
}

/// What [`zerlegen_mit`] found besides the words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Befund {
    /// A quote or a `\` at the end stayed open.
    offen: bool,
    /// A `#` at the start of a word or a `<<` outside quotes: bash reads the text otherwise than the first reading, so
    /// [`ab_rang_2`] reads it a second time with [`Lesart::bash`].
    bash_anders: bool,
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

/// [`zerlegen`] one command at a time: `je_befehl` gets the words of each command as it ends, and whether it stands in the
/// body of a here document, so 8 MiB of text never stand in memory as words at once.
///
/// The loop walks the bytes once and never jumps back. All bytes with a meaning are ASCII, so a piece between two of them
/// ends on a character border; a word takes each piece whole, and borrows it while it is the only one. With [`Lesart::bash`]
/// a comment is skipped, and the body of a here document is split on its own as [`Lesart::rumpf`] after the line that starts
/// it, so a quote in either shifts no later quote (form B5 of a review of stage 9a). The loop skips each byte of a body once.
///
/// The states of the one loop share its locals; split into functions they would pass them all, so the length stays.
#[allow(clippy::too_many_lines)]
fn zerlegen_mit<'a>(
    text: &'a str,
    art: Lesart,
    je_befehl: &mut dyn FnMut(&[Wort<'a>], bool),
) -> Befund {
    let b = text.as_bytes();
    let mut befund = Befund::default();
    // The here documents of the line: word and whether tabs are stripped (only with `art.bash`).
    let mut dokumente: Vec<(Vec<u8>, bool)> = Vec::new();
    let mut befehl: Vec<Wort<'a>> = Vec::new();
    // Whether the last word of `befehl` still grows. A word stands in `befehl` from its first piece on, so it never moves.
    let mut im_wort = false;
    let mut lage = Lage::Frei;
    // The start of the piece that the word has not taken yet.
    let mut anfang = 0;
    // The bytes before this index belong to a command substitution `$(…)` inside `"…"` that the word takes whole (but its `)`).
    let mut weiter_ab = 0;
    // Set after a substitution without an end: every later one is free at once, so the time stays linear.
    let mut ohne_ende = false;
    // The `${` inside the open `"…"` that no `}` has closed yet.
    let mut klammern = 0_usize;
    for (i, &c) in b.iter().enumerate() {
        if i < weiter_ab {
            continue;
        }
        match lage {
            Lage::Frei => match c {
                // `>` ends a word like white space: the shell reads a redirection glued to a word as a word of its own.
                b' ' | b'\t' | b'\r' | b'>' => {
                    anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                    im_wort = false;
                    anfang = i + 1;
                }
                // `<` ends a word too; `<<` and the here string `<<<` are one operator, so the next `<` starts nothing.
                b'<' => {
                    anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                    im_wort = false;
                    let zeichenfolge = b[i..].starts_with(b"<<<");
                    let dokument = !zeichenfolge && b[i..].starts_with(b"<<");
                    befund.bash_anders |= dokument;
                    anfang = i + if zeichenfolge {
                        3
                    } else {
                        1 + usize::from(dokument)
                    };
                    // The word of a here document is no word of the command; its body follows the line.
                    if let Some((wort, ohne_tabs, ende)) = (dokument && art.bash)
                        .then(|| dokument_wort(b, i + 2))
                        .flatten()
                    {
                        dokumente.push((wort, ohne_tabs));
                        anfang = ende;
                    }
                    weiter_ab = anfang;
                }
                b'\n' | b';' | b'&' | b'|' | b'(' | b')' => {
                    anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                    im_wort = false;
                    if !befehl.is_empty() {
                        je_befehl(&befehl, art.rumpf);
                        befehl.clear();
                    }
                    anfang = i + 1;
                    if c == b'\n' && !dokumente.is_empty() {
                        anfang = rumpfe(text, anfang, std::mem::take(&mut dokumente), je_befehl);
                        weiter_ab = anfang;
                    }
                }
                // bash reads a comment from `#` at the start of a word to the end of the line.
                b'#' if !im_wort => {
                    befund.bash_anders = true;
                    if art.bash {
                        let ende = b[i..]
                            .iter()
                            .position(|&x| x == b'\n')
                            .map_or(b.len(), |n| i + n);
                        weiter_ab = ende;
                        anfang = ende;
                    }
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
                // The piece since `anfang` is part of the growing word, so marking it before the piece is taken is the same word.
                b'$' | b'{' | b'*' | b'?' | b'[' => {
                    wachsend(&mut befehl, &mut im_wort).frei = true;
                }
                // A substitution in backticks ends at the next backtick without `\` before it; quotes inside count not. Its
                // text is split on its own as commands, and the word around it is free. alt: the backtick was a character of
                // the word, so `` echo `git commit -n` `` held no git call.
                b'`' => {
                    anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                    wachsend(&mut befehl, &mut im_wort).frei = true;
                    anfang = i + 1;
                    if let Some(e) = (!ohne_ende).then(|| rueck_ende(b, i + 1)).flatten() {
                        let art_innen = Lesart { rueck: true, ..art };
                        let drin = zerlegen_mit(&text[i + 1..e], art_innen, je_befehl);
                        befund.offen |= drin.offen;
                        befund.bash_anders |= drin.bash_anders;
                        anfang = e + 1;
                        weiter_ab = e + 1;
                    } else {
                        ohne_ende = true;
                    }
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
                // bash starts a new `"…"` inside `${…}`; here the word ends its quote, so it is free (fail closed).
                wachsend(&mut befehl, &mut im_wort).frei |= klammern > 0;
                klammern = 0;
                lage = Lage::Frei;
                anfang = i + 1;
            }
            Lage::Doppelt if c == b'}' => klammern = klammern.saturating_sub(1),
            // bash reads `'` in `${…}` in `"…"` as a quote after some operators (`"${x#'a'}"`): the word is free.
            Lage::Doppelt if c == b'\'' && klammern > 0 => {
                wachsend(&mut befehl, &mut im_wort).frei = true;
            }
            Lage::Doppelt if c == b'\\' => {
                anhaengen(&mut befehl, &mut im_wort, &text[anfang..i]);
                lage = Lage::DoppeltNachRueckstrich;
                anfang = i + 1;
            }
            Lage::Doppelt if c == b'$' || c == b'`' => {
                let w = wachsend(&mut befehl, &mut im_wort);
                w.doppelt = true;
                klammern += usize::from(text[i..].starts_with("${"));
                // bash reads `"$(…)"` as one word, with its own quotes inside (decision of the owner of the contract,
                // 15.12.2026): the word takes the substitution whole. Without a sure end it is free (fail closed).
                if c == b'$' && b.get(i + 1) == Some(&b'(') {
                    let ende = (!ohne_ende).then(|| ersetzung_ende(b, i + 2)).flatten();
                    if let Some(e) = ende {
                        // The `)` at `e` has no meaning inside `"…"`, so the loop may go on with it.
                        weiter_ab = e;
                    } else {
                        ohne_ende = true;
                        w.frei = true;
                    }
                } else if c == b'`' {
                    // In `"…"` the substitution ends at the next backtick without `\` too, whatever quotes stand inside; the
                    // word takes it whole (alt: an inner `"` ended the quote and could hide an option behind it).
                    if let Some(e) = (!ohne_ende).then(|| rueck_ende(b, i + 1)).flatten() {
                        weiter_ab = e + 1;
                    } else {
                        ohne_ende = true;
                        w.frei = true;
                    }
                }
            }
            Lage::Einfach | Lage::Doppelt => {}
            // A `\` at the line end joins the lines: the shell removes both characters, and the word goes on (outside and
            // inside `"…"`).
            Lage::NachRueckstrich | Lage::DoppeltNachRueckstrich if c == b'\n' => {
                anfang = i + 1;
                lage = if lage == Lage::NachRueckstrich {
                    Lage::Frei
                } else {
                    Lage::Doppelt
                };
            }
            // The protected character starts the next piece; outside quotes the raw text keeps the `\` before it.
            Lage::NachRueckstrich => {
                let w = wachsend(&mut befehl, &mut im_wort);
                w.roh.get_or_insert_with(|| w.text.to_string()).push('\\');
                // A shell that reads the text again takes `` \` `` as a backtick, and inside backticks `\$` and `\\` as well.
                w.frei |= c == b'`' || (art.rueck && matches!(c, b'$' | b'\\'));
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
        je_befehl(&befehl, art.rumpf);
    }
    befund.offen |= lage != Lage::Frei;
    befund
}

/// The index of the backtick that ends a substitution whose text starts at `anfang`: the next backtick without `\` before it.
/// `None` without one.
fn rueck_ende(b: &[u8], anfang: usize) -> Option<usize> {
    let mut geschuetzt = false;
    for (j, &c) in b.get(anfang..)?.iter().enumerate() {
        if geschuetzt {
            geschuetzt = false;
        } else if c == b'\\' {
            geschuetzt = true;
        } else if c == b'`' {
            return Some(anfang + j);
        }
    }
    None
}

/// Splits the bodies of the here documents `dokumente` of a line, from `anfang` right after its line end, each to the line of
/// its word (or to the end of the text) and on its own as [`Lesart::rumpf`]. Returns the index after the line of the last word.
fn rumpfe<'a>(
    text: &'a str,
    mut anfang: usize,
    dokumente: Vec<(Vec<u8>, bool)>,
    je_befehl: &mut dyn FnMut(&[Wort<'a>], bool),
) -> usize {
    let rumpf = Lesart {
        rumpf: true,
        ..Lesart::default()
    };
    for (wort, ohne_tabs) in dokumente {
        let Some(ende) = dokument_ende(text.as_bytes(), anfang, &wort, ohne_tabs) else {
            zerlegen_mit(&text[anfang..], rumpf, je_befehl);
            return text.len();
        };
        // The line of the word is no part of the body; it is short, so the search back stays linear.
        let zeile = text[anfang..ende]
            .rfind('\n')
            .map_or(anfang, |n| anfang + n);
        zerlegen_mit(&text[anfang..zeile], rumpf, je_befehl);
        anfang = (ende + 1).min(text.len());
    }
    anfang
}

/// Where [`ersetzung_ende`] stands: in the commands of a substitution or of `(…)`, in an arithmetic expression `((…))`,
/// inside `$[…]` or `${…}` (with the character that ends it), in the index `[…]` right behind a name, inside `"…"`, inside
/// `${…}` in `"…"`, or inside `` `…` ``.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ebene {
    Befehl,
    Rechnung,
    Klammer(u8),
    Index,
    Doppelt,
    KlammerDoppelt,
    Rueckwaerts,
}

/// The level that a `(` opens, with `rest` the text behind it: a second `(` right there makes it an arithmetic expression.
fn ebene_der_klammer(rest: &[u8]) -> Ebene {
    if rest.first() == Some(&b'(') {
        Ebene::Rechnung
    } else {
        Ebene::Befehl
    }
}

/// The level that a `$` outside `"…"` opens with the character after it (`$(`, `$[` or `${`), and the text behind that
/// character; `None` for every other `$`.
fn ebene_nach_dollar(rest: &[u8]) -> Option<(Ebene, &[u8])> {
    let (&c, danach) = rest.split_first()?;
    let ebene = match c {
        b'(' => ebene_der_klammer(danach),
        b'[' => Ebene::Klammer(b']'),
        b'{' => Ebene::Klammer(b'}'),
        _ => return None,
    };
    Some((ebene, danach))
}

/// Whether the character `c` of the level `ebene`, with `rest` the text behind it, leaves the substitution without a sure end
/// (see [`ersetzung_ende`]).
///
/// With `dokument` a here document is open: a line end inside quotes or brackets leaves the start of its body unsure. A `\` at
/// the line end before `#` at the start of a word is a character for bash 3.2.57 and a comment for zsh (measured 15.12.2026).
fn ohne_sicheres_ende(ebene: Ebene, c: u8, rest: &[u8], wortanfang: bool, dokument: bool) -> bool {
    match (ebene, c) {
        (Ebene::Befehl, b'\\') => wortanfang && rest.starts_with(b"\n#"),
        (_, b'\n') if dokument => ebene != Ebene::Befehl,
        (Ebene::Befehl | Ebene::Rechnung | Ebene::Index, b'c') => {
            wortanfang
                && rest.starts_with(b"ase")
                && rest.get(3).is_none_or(u8::is_ascii_whitespace)
        }
        (Ebene::Rechnung | Ebene::Klammer(_) | Ebene::Index, b'<') => rest.first() == Some(&b'<'),
        (Ebene::Rechnung | Ebene::Index, b'#') => wortanfang,
        // bash reads `'` in `${…}` in `"…"` as a quote after some operators and as a character after others.
        (Ebene::Index, b')' | b'\n') | (Ebene::KlammerDoppelt, b'"' | b'\'') => true,
        _ => false,
    }
}

/// The text behind `'…'`, with `rest` the text behind its first `'`; `None` without an end. With `ansi` it is `$'…'`, where
/// bash reads `\'` as a character and sh as the end: `None` as well.
fn nach_einfach(rest: &[u8], ansi: bool) -> Option<&[u8]> {
    let mut teile = rest.splitn(2, |&x| x == b'\'');
    let inhalt = teile.next()?;
    let rueckstriche = inhalt.iter().rev().take_while(|&&x| x == b'\\').count();
    if ansi && !rueckstriche.is_multiple_of(2) {
        return None;
    }
    teile.next()
}

/// The index of the `)` that ends the command substitution whose text starts at `anfang` (right after `$(`), as bash reads
/// it: `'…'`, `"…"`, `` `…` ``, `\`, nested `(…)` and `$(…)`, a comment from `#` at the start of a word to the end of the line,
/// and the body of a here document (`<<` or `<<-` with its word, from the next line to the line of that word); `<<<` is a here
/// string without a body. `None` when the text ends before, at the word `case` (also right after a nested `$(`), whose
/// patterns end with a `)` that closes nothing, at `<<` inside `((`, `$[…]` or `${…}`, which shifts there and starts no here
/// document, or at `#` at the start of a word inside `((`, which is no comment there (decisions of the owner of the contract,
/// 15.12.2026). Three more forms have no sure end (decision of 15.12.2026): in `name[…]`, which bash reads as one index or as
/// words by its place, each character the two readings take differently (`<<`, `)`, a line end, `#` or `case` at the start of a
/// word); `$'…'` with `\'`; and a `"` inside `${…}` inside `"…"`. The loop only walks forward.
fn ersetzung_ende(b: &[u8], anfang: usize) -> Option<usize> {
    let mut dokumente: Vec<(Vec<u8>, bool)> = Vec::new();
    let mut wortanfang = true;
    // The character of the last round.
    let mut vorher = b' ';
    // The text not read yet. Every round takes at least one byte of it, so no wrong count can make the loop endless.
    let mut rest = b.get(anfang..)?;
    let mut stapel = vec![ebene_der_klammer(rest)];
    while let Some((&c, danach)) = rest.split_first() {
        let ab_hier = rest;
        rest = danach;
        let ebene = *stapel.last()?;
        if ohne_sicheres_ende(ebene, c, rest, wortanfang, !dokumente.is_empty()) {
            return None;
        }
        // The order counts: first the characters of every level, then those of `` `…` `` and `"…"`, then those outside quotes.
        match (ebene, c) {
            // A `\` at the line end joins the lines and leaves the start of the word as it was.
            (_, b'\\') if rest.first() == Some(&b'\n') => {
                rest = &rest[1..];
                continue;
            }
            (_, b'\\') => rest = rest.get(1..).unwrap_or_default(),
            (Ebene::Rueckwaerts, b'`')
            | (Ebene::Doppelt, b'"')
            | (Ebene::KlammerDoppelt, b'}')
            | (Ebene::Index, b']') => {
                stapel.pop();
            }
            (Ebene::Rueckwaerts, _) => {}
            (_, b'`') => stapel.push(Ebene::Rueckwaerts),
            (Ebene::Doppelt | Ebene::KlammerDoppelt, b'$') => {
                if let Some(nach) = rest.strip_prefix(b"(") {
                    stapel.push(ebene_der_klammer(nach));
                    rest = nach;
                    wortanfang = true;
                    continue;
                }
                if rest.first() == Some(&b'{') {
                    stapel.push(Ebene::KlammerDoppelt);
                }
            }
            (Ebene::Doppelt | Ebene::KlammerDoppelt, _) => {}
            (_, b'\'') => rest = nach_einfach(rest, false)?,
            (_, b'"') => stapel.push(Ebene::Doppelt),
            (_, b'$') => {
                if let Some((neu, nach)) = ebene_nach_dollar(rest) {
                    stapel.push(neu);
                    rest = nach;
                    wortanfang = true;
                    continue;
                }
                if let Some(nach) = rest.strip_prefix(b"'") {
                    rest = nach_einfach(nach, true)?;
                }
            }
            (Ebene::Klammer(zu), _) if c == zu => {
                stapel.pop();
            }
            (Ebene::Klammer(b']') | Ebene::Index, b'[') | (Ebene::Rechnung, b'(') => {
                stapel.push(ebene);
            }
            (Ebene::Klammer(_) | Ebene::Index, _) => {}
            // Behind a name, also one that a `\` at the line end splits.
            (Ebene::Befehl, b'[')
                if !wortanfang
                    && (vorher.is_ascii_alphanumeric() || matches!(vorher, b'_' | b'\\')) =>
            {
                stapel.push(Ebene::Index);
            }
            (_, b'(') => stapel.push(ebene_der_klammer(rest)),
            (_, b')') => {
                stapel.pop();
                if stapel.is_empty() {
                    return Some(b.len() - ab_hier.len());
                }
            }
            (_, b'#') if wortanfang => {
                rest = &rest[rest.iter().position(|&x| x == b'\n')?..];
                continue;
            }
            (_, b'<') => {
                if let Some(nach) = rest.strip_prefix(b"<<") {
                    rest = nach;
                } else if let Some(nach) = rest.strip_prefix(b"<") {
                    let (wort, ohne_tabs, ende) = dokument_wort(nach, 0)?;
                    dokumente.push((wort, ohne_tabs));
                    rest = nach.get(ende..)?;
                }
            }
            (_, b'\n') => {
                // The line end behind the word stays in `rest`: it starts a line for the next here document and a word here.
                for (wort, ohne_tabs) in std::mem::take(&mut dokumente) {
                    rest = &rest[dokument_ende(rest, 0, &wort, ohne_tabs)?..];
                }
            }
            _ => {}
        }
        wortanfang = matches!(c, b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'(' | b')');
        vorher = c;
    }
    None
}

/// The word of a here document from `i` (right after `<<`): `-` before it strips tabs, quotes and `\` leave it. Returns the
/// word, whether tabs are stripped, and the index after it; `None` for an empty word or an open quote.
fn dokument_wort(b: &[u8], i: usize) -> Option<(Vec<u8>, bool, usize)> {
    let text = b.get(i..)?;
    let nach_strich = text.strip_prefix(b"-");
    let ohne_tabs = nach_strich.is_some();
    // The text not read yet, a slice that only shrinks.
    let mut rest = nach_strich.unwrap_or(text);
    while let [b' ' | b'\t', danach @ ..] = rest {
        rest = danach;
    }
    let mut wort = Vec::new();
    let mut zitat: Option<u8> = None;
    while let Some((&c, mut danach)) = rest.split_first() {
        match zitat {
            Some(q) if c == q => zitat = None,
            Some(_) => wort.push(c),
            None => match c {
                b'\'' | b'"' => zitat = Some(c),
                b'\\' => {
                    let (&geschuetzt, hinter) = danach.split_first()?;
                    wort.push(geschuetzt);
                    danach = hinter;
                }
                b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b'(' | b')' | b'<' | b'>' => break,
                _ => wort.push(c),
            },
        }
        rest = danach;
    }
    (zitat.is_none() && !wort.is_empty()).then_some((wort, ohne_tabs, b.len() - rest.len()))
}

/// The end of the line that holds only `wort` (after tabs with `ohne_tabs`), from the line that starts at `anfang`: the index
/// of its line end, or the end of the text for a last line. `None` when no line is the word.
fn dokument_ende(b: &[u8], anfang: usize, wort: &[u8], ohne_tabs: bool) -> Option<usize> {
    // The lines not read yet, a slice that only shrinks.
    let mut rest = b.get(anfang..)?;
    loop {
        let mut teile = rest.splitn(2, |&x| x == b'\n');
        let mut zeile = teile.next()?;
        let danach = teile.next();
        while ohne_tabs && zeile.first() == Some(&b'\t') {
            zeile = &zeile[1..];
        }
        if zeile == wort {
            return Some(b.len() - danach.map_or(0, |d| d.len() + 1));
        }
        rest = danach?;
    }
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
            frei: false,
            doppelt: false,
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

/// The variables of rank 1 besides `GIT_CONFIG*`: each names another git folder or work tree, so git reads other hooks or
/// none, or another exec folder, which git puts before `PATH`, so the hook starts another program as `git` (decisions of
/// the owner of the contract, 14.12.2026).
const ORT_VARIABLEN: [&[u8]; 4] = [b"DIR", b"COMMON_DIR", b"WORK_TREE", b"EXEC_PATH"];

/// A byte of a name of a variable.
fn namenszeichen(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// What a mention of a name of [`ORT_VARIABLEN`] does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Zugriff {
    Setzen,
    Lesen,
    Unklar,
}

/// The builtins and programs that set a variable by its name without `=` (bash, cmd, PowerShell; in any case).
const SETZT_NAMEN: [&str; 16] = [
    "declare",
    "export",
    "getopts",
    "local",
    "mapfile",
    "new-item",
    "ni",
    "printf",
    "read",
    "readarray",
    "readonly",
    "set-item",
    "set-variable",
    "setx",
    "si",
    "typeset",
];

/// Rank 1 (decisions of the owner of the contract, 14.12.2026 and 15.12.2026): in any case at the start of a name (no
/// letter, digit or `_` before it) `GIT_CONFIG` is [`Code::GitConfigEnv`]; so is `GIT_DIR`, `GIT_COMMON_DIR`,
/// `GIT_WORK_TREE` or `GIT_EXEC_PATH` as a whole name in a form that sets it (see [`ort_zugriff`]). Another mention of such a
/// name that is neither read nor unset is [`Code::Unklar`]: the stage cannot tell whether it sets it. The search starts at each
/// `_`, the fourth character of the name, which the standard library finds fast; the start of the command and its first word
/// move forward with it, so the time stays linear.
fn rang_1(text: &str) -> Option<Code> {
    let b = text.as_bytes();
    let mut ergebnis = None;
    let mut befehl_anfang = 0;
    let mut gelesen_bis = 0;
    // The first word of the command at `befehl_anfang`, read once per command, so many names in one command stay linear.
    let mut erstes: Option<&[u8]> = None;
    for (u, _) in text.match_indices('_') {
        if u < 3 || !b[u - 3..u].eq_ignore_ascii_case(b"GIT") || (u > 3 && namenszeichen(b[u - 4]))
        {
            continue;
        }
        let anfang = u - 3;
        if let Some(t) = b[gelesen_bis..anfang].iter().rposition(|c| {
            matches!(
                c,
                b';' | b'&' | b'|' | b'\n' | b'(' | b')' | b'`' | b'{' | b'}'
            )
        }) {
            befehl_anfang = gelesen_bis + t + 1;
            erstes = None;
        }
        gelesen_bis = anfang;
        let rest = &b[u + 1..];
        if rest
            .get(..6)
            .is_some_and(|w| w.eq_ignore_ascii_case(b"CONFIG"))
        {
            return Some(Code::GitConfigEnv);
        }
        let Some(n) = ORT_VARIABLEN.iter().find(|n| {
            rest.get(..n.len())
                .is_some_and(|w| w.eq_ignore_ascii_case(n))
                && rest.get(n.len()).is_none_or(|c| !namenszeichen(*c))
        }) else {
            continue;
        };
        let wort = *erstes.get_or_insert_with(|| erstes_wort(&b[befehl_anfang..anfang]));
        match ort_zugriff(b, befehl_anfang, anfang, u + 1 + n.len(), wort) {
            Zugriff::Setzen => return Some(Code::GitConfigEnv),
            Zugriff::Unklar => ergebnis = Some(Code::Unklar),
            Zugriff::Lesen => {}
        }
    }
    ergebnis
}

/// The first word of a command (at most 16 bytes, enough for every name of [`SETZT_NAMEN`]).
fn erstes_wort(befehl: &[u8]) -> &[u8] {
    let Some(a) = befehl.iter().position(|c| !matches!(c, b' ' | b'\t')) else {
        return &[];
    };
    let rest = &befehl[a..befehl.len().min(a + 16)];
    &rest[..rest
        .iter()
        .position(|c| matches!(c, b' ' | b'\t'))
        .unwrap_or(rest.len())]
}

/// What the name at `anfang..ende` of `b` does in the command from `befehl` with the first word `erstes`, in this order:
/// `=`, `+=`, `:=` or `,` after it (spaces, tabs and quotes between count: `"GIT_DIR"=x`, `GIT_DIR'=x'`, `${GIT_DIR:=x}`,
/// `SetEnvironmentVariable('GIT_DIR', …)`) sets it; `$env:` or `${env:` before it reads it, `env:` alone sets it (`Set-Item
/// env:GIT_DIR`); `$`, `${`, `${#`, `${!`, `%` or `--unset=` before it reads or unsets it; a command whose first word is in
/// [`SETZT_NAMEN`] sets it, one with `unset` unsets it; `-u` as the word before it unsets it (`env -u`). Every other mention
/// is unclear.
fn ort_zugriff(b: &[u8], befehl: usize, anfang: usize, ende: usize, erstes: &[u8]) -> Zugriff {
    let nach = b[ende..]
        .iter()
        .position(|c| !matches!(c, b' ' | b'\t' | b'\'' | b'"'))
        .map_or(&[][..], |n| &b[ende + n..]);
    if [&b"="[..], b"+=", b":=", b","]
        .iter()
        .any(|z| nach.starts_with(z))
    {
        return Zugriff::Setzen;
    }
    let vor = &b[..anfang];
    let endet =
        |z: &[u8]| vor.len() >= z.len() && vor[vor.len() - z.len()..].eq_ignore_ascii_case(z);
    if endet(b"$env:") || endet(b"${env:") {
        return Zugriff::Lesen;
    }
    if endet(b"env:") {
        return Zugriff::Setzen;
    }
    if [&b"$"[..], b"${", b"${#", b"${!", b"%", b"--unset="]
        .iter()
        .any(|z| endet(z))
    {
        return Zugriff::Lesen;
    }
    if SETZT_NAMEN
        .iter()
        .any(|n| erstes.eq_ignore_ascii_case(n.as_bytes()))
    {
        return Zugriff::Setzen;
    }
    if erstes == b"unset" {
        return Zugriff::Lesen;
    }
    let davor = &b[befehl..anfang];
    // No name starts right after a letter (see [`rang_1`]), so a `-u` at the end is a word of its own before the name.
    let wort_davor = davor
        .iter()
        .rposition(|c| !matches!(c, b' ' | b'\t'))
        .map_or(&[][..], |n| &davor[..=n]);
    if wort_davor
        .strip_suffix(b"-u")
        .is_some_and(|v| matches!(v.last(), None | Some(b' ' | b'\t')))
    {
        return Zugriff::Lesen;
    }
    Zugriff::Unklar
}

/// Whether `text` holds `push` in any case.
fn enthaelt_push(text: &str) -> bool {
    enthaelt(text, "push")
}

/// A git call: the last path part of the word is `git` or `git.exe`, in any case.
fn ist_git(wort: &str) -> bool {
    let b = wort.as_bytes();
    if !matches!(b.last(), Some(b't' | b'T' | b'e' | b'E')) {
        return false;
    }
    // Neither name holds `/` or `\`: the word ends with the name, and before it stands a separator or nothing. A backtick
    // counts as a separator, as in `` \`git `` that a shell reads again.
    let endet = |name: &[u8]| {
        b.len() >= name.len()
            && b[b.len() - name.len()..].eq_ignore_ascii_case(name)
            && (b.len() == name.len() || matches!(b[b.len() - name.len() - 1], b'/' | b'\\' | b'`'))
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

/// The text without `^`: `cmd` removes it outside quotes (`--no-ver^ify` is `--no-verify` there).
fn ohne_caret(text: &str) -> Cow<'_, str> {
    if text.contains('^') {
        Cow::Owned(text.replace('^', ""))
    } else {
        Cow::Borrowed(text)
    }
}

/// The value of `-c` or `--config-env`: `<name>=…`, also with `^` of `cmd` in the name.
fn setzt_hookpfad(wert: &str) -> Option<Code> {
    let wert = ohne_caret(wert);
    let name = wert.split('=').next().unwrap_or(&wert);
    hookpfad_name(name).then_some(Code::Hookpfad)
}

/// A value of `-c` or `--config-env` that the shell or `cmd` may turn into another name or into several words: a word of the
/// shell ([`Wort::frei`] or [`Wort::doppelt`], also `"$x"`), or `$`, `` ` `` or `%` anywhere. The name is then not known, so
/// it counts as `core.hooksPath` with any subcommand (decision of the owner of the contract, 15.12.2026; alt: rank 4).
fn wert_der_shell(wort: &Wort, zuweisung: &str) -> Option<Code> {
    (wort.frei || wort.doppelt || erweitert(zuweisung)).then_some(Code::Hookpfad)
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
/// word is a path. A word the shell expands counts as `-n` (fail closed): in the place of an option with any [`Wort::frei`] or
/// [`Wort::doppelt`] character, as the value of an option only with a [`Wort::frei`] one, because a value in `"…"` stays one
/// word (`git commit -m "$(cat datei)"` passes, `git commit -m $x` does not).
///
/// For `cmd` and PowerShell (decision of the owner of the contract, 15.12.2026) a word in the place of an option with `%` or
/// an `@` at its start counts as `-n` too, and `^` is removed before the word is read.
///
/// With `angehaengt` (after `xargs`) an unknown word follows the last one, so the end of the words counts as `-n` as well.
fn commit_ohne_hooks<'a, 'b: 'a>(
    mut args: impl Iterator<Item = &'a Wort<'b>>,
    angehaengt: bool,
) -> bool {
    while let Some(wort) = args.next() {
        if wort.frei || wort.doppelt || wort.text.contains('%') || wort.text.starts_with('@') {
            return true;
        }
        let arg = ohne_caret(&wort.text);
        let arg = &*arg;
        if arg == "--" {
            return false;
        }
        if ist_no_verify(arg) {
            return true;
        }
        if COMMIT_WERT_LANG.contains(&arg) {
            if args.next().is_some_and(|w| w.frei) {
                return true;
            }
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
                if i + 1 == buendel.len() && args.next().is_some_and(|w| w.frei) {
                    return true;
                }
                break;
            }
        }
    }
    angehaengt
}

/// A section that holds a setting of [`hookpfad_name`]: `core`, `include` or `includeIf.<…>`, in any case.
fn hook_abschnitt(name: &str) -> bool {
    name.eq_ignore_ascii_case("core")
        || name.eq_ignore_ascii_case("include")
        || name
            .as_bytes()
            .get(..10)
            .is_some_and(|a| a.eq_ignore_ascii_case(b"includeif."))
}

/// A configuration file of the git folder: the last path part is `config` or `config.worktree`, in any case. Windows names the
/// same file also with the stream `::$DATA`, with dots or spaces at the end, and with a short name `CONFIG~<n>…`.
fn git_konfigdatei(pfad: &str) -> bool {
    let letzter = letzter_teil(pfad, false);
    let n = letzter.len().saturating_sub(7);
    let letzter = match letzter.get(n..) {
        Some(e) if e.eq_ignore_ascii_case("::$data") => &letzter[..n],
        _ => letzter,
    };
    let letzter = letzter.trim_end_matches(['.', ' ']);
    letzter.eq_ignore_ascii_case("config")
        || letzter.eq_ignore_ascii_case("config.worktree")
        || letzter
            .get(..7)
            .is_some_and(|a| a.eq_ignore_ascii_case("config~"))
}

/// Whether `arg` is the long option `voll` or a start of it with at least `min` characters: git takes a unique start of a long
/// option, and `min` is the shortest one that is unique among the long options of `git config` of git 2.54 (decision of the
/// owner of the contract, 15.12.2026).
fn lange_option(arg: &str, voll: &str, min: usize) -> bool {
    arg.len() >= min && voll.starts_with(arg)
}

/// Rank 2 for the arguments of `git config` (`args` after the word `config`): a name of [`hookpfad_name`]; `--remove-section`
/// or `--rename-section` (also the forms `remove-section` and `rename-section` as the first word) with a section of
/// [`hook_abschnitt`] anywhere; `--edit`, `-e` (also in a bundle) and `edit` as the first word; `-f`, `--file` or `--file=` on a
/// file of [`git_konfigdatei`] (decision of the owner of the contract, 14.12.2026). Each of them removes or moves
/// `core.hooksPath` without naming it.
///
/// A unique start of `--edit`, `--remove-section`, `--rename-section` and `--file` counts like the option (`--ed`,
/// `--rem`, `--ren`, `--fil`), and `^` of `cmd` is removed first. An argument the shell expands ([`Wort::frei`] or
/// [`Wort::doppelt`]) counts as a name of [`hookpfad_name`]: its text is not known (decisions of the owner of the contract,
/// 15.12.2026).
fn config_verschiebt_hooks(args: &[Wort]) -> bool {
    if args.iter().any(|w| w.frei || w.doppelt) {
        return true;
    }
    // The file of `-f` and `--file`, in the text after the shell rules or in the raw text with `\` (a Windows path). A raw
    // text always holds a `\`, so its last path part is that of the file also when an option stands glued before it.
    let roh_datei = |w: &Wort| w.roh.as_deref().is_some_and(git_konfigdatei);
    let datei = |w: Option<&Wort>| w.is_some_and(|w| git_konfigdatei(&w.text) || roh_datei(w));
    let mut it = args.iter();
    let mut abschnitte = false;
    let mut hookabschnitt = false;
    let mut erstes = true;
    while let Some(wort) = it.next() {
        let a = ohne_caret(&wort.text);
        let a = &*a;
        if hookpfad_name(a) || lange_option(a, "--edit", 4) {
            return true;
        }
        if lange_option(a, "--remove-section", 5) || lange_option(a, "--rename-section", 5) {
            abschnitte = true;
            continue;
        }
        if lange_option(a, "--file", 5) {
            if datei(it.next()) {
                return true;
            }
            continue;
        }
        if let Some((name, d)) = a.split_once('=')
            && lange_option(name, "--file", 5)
        {
            if git_konfigdatei(d) || roh_datei(wort) {
                return true;
            }
            continue;
        }
        if a.starts_with("--") {
            continue;
        }
        if let Some(buendel) = a.strip_prefix('-').filter(|b| !b.is_empty()) {
            for (i, c) in buendel.char_indices() {
                if c == 'e' {
                    return true;
                }
                if c == 'f' {
                    let treffer = if i + 1 == buendel.len() {
                        datei(it.next())
                    } else {
                        git_konfigdatei(&buendel[i + 1..]) || roh_datei(wort)
                    };
                    if treffer {
                        return true;
                    }
                    break;
                }
            }
            continue;
        }
        if std::mem::take(&mut erstes) {
            if a == "edit" {
                return true;
            }
            if a == "remove-section" || a == "rename-section" {
                abschnitte = true;
                continue;
            }
        }
        hookabschnitt |= hook_abschnitt(a);
    }
    abschnitte && hookabschnitt
}

/// The name `extensions.worktreeConfig` in any case anywhere in `text`: with it false git no longer reads `config.worktree`,
/// where the starter sets `core.hooksPath` (contract 13.3).
fn nennt_worktree_config(text: &str) -> bool {
    const NAME: &[u8] = b"extensions.worktreeconfig";
    text.as_bytes()
        .windows(NAME.len())
        .any(|w| w.eq_ignore_ascii_case(NAME))
}

/// Ranks 2 to 5 for one git call; `args` are the words after the word of git.
fn git_aufruf(args: &[Wort], umfeld: Umfeld) -> Option<Code> {
    let mut ergebnis = args
        .iter()
        .any(|w| nennt_worktree_config(&w.text))
        .then_some(Code::Hookpfad);
    // The words not read yet. A slice that only shrinks, not an index: a mutant of a counter could make the loop below endless.
    let mut rest = args;
    let mut naechstes = || {
        let worte: &[Wort] = rest;
        let (w, danach) = worte.split_first()?;
        rest = danach;
        Some(w)
    };
    let unterbefehl = loop {
        let Some(wort) = naechstes() else {
            // Without a subcommand; after `xargs` it comes from the input.
            return hoeher(ergebnis, umfeld.angehaengt.then_some(Code::Unklar));
        };
        let t = &*wort.text;
        if !t.starts_with('-') {
            break t;
        }
        // Rank 1 like `GIT_DIR` and `GIT_WORK_TREE`: another git folder or work tree, so git reads other hooks or none
        // (decision of the owner of the contract, 14.12.2026). `-C` stays: git then still finds the hooks of that repository.
        // `--exec-path=` with a value is rank 1 like `GIT_EXEC_PATH`; `--exec-path` alone only prints the folder.
        if ["--git-dir", "--work-tree"]
            .iter()
            .any(|o| t == *o || t.strip_prefix(o).is_some_and(|r| r.starts_with('=')))
            || t.starts_with("--exec-path=")
        {
            return Some(Code::GitConfigEnv);
        }
        if MIT_WERT.contains(&t) {
            // A value the shell expands may become several words, such as `-C {.,-c,core.hooksPath=/x}` or `-C $x` with
            // spaces in `x`, and with them another global option: unclear (fail closed). A value in `"…"` stays one word.
            if naechstes().is_some_and(|w| w.frei) {
                return hoeher(ergebnis, Some(Code::Unklar));
            }
        } else if t == "-c" || t == "--config-env" {
            let Some(w) = naechstes() else {
                return hoeher(ergebnis, umfeld.angehaengt.then_some(Code::Unklar));
            };
            ergebnis = hoeher(
                ergebnis,
                hoeher(setzt_hookpfad(&w.text), wert_der_shell(w, &w.text)),
            );
            ergebnis = hoeher(ergebnis, alias_im_wert(t != "-c", &w.text, umfeld));
        } else if let Some(wert) = t.strip_prefix("--config-env=") {
            ergebnis = hoeher(
                ergebnis,
                hoeher(setzt_hookpfad(wert), wert_der_shell(wort, wert)),
            );
            ergebnis = hoeher(ergebnis, alias_im_wert(true, wert, umfeld));
        } else if wort.frei
            || !(OHNE_WERT.contains(&t) || MIT_GLEICH.iter().any(|p| t.starts_with(p)))
        {
            // An option the shell expands (`--namespace=$x`) is unclear like an unknown one.
            return hoeher(ergebnis, Some(Code::Unklar));
        }
    };
    hoeher(ergebnis, unterbefehl_pruefen(unterbefehl, rest, umfeld))
}

/// Ranks 2 to 5 for the subcommand `unterbefehl` of a git call with its arguments `args`. After `xargs` an unknown word may
/// follow them: `config` then counts as rank 2, `commit` as rank 5 (unless `--` stood before), `push` as rank 4.
fn unterbefehl_pruefen(unterbefehl: &str, args: &[Wort], umfeld: Umfeld) -> Option<Code> {
    if UNTERBEFEHLE.binary_search(&unterbefehl).is_err() {
        return Some(Code::Unklar);
    }
    match unterbefehl {
        "config" => {
            // The value of an alias is the word after its name (`git config [set] alias.<name> <wert>`).
            let alias = args
                .iter()
                .position(|w| ist_alias(&w.text))
                .and_then(|j| args.get(j + 1))
                .and_then(|w| alias_pruefen(&w.text, umfeld));
            let hooks = config_verschiebt_hooks(args) || umfeld.angehaengt;
            hoeher(hooks.then_some(Code::Hookpfad), alias)
        }
        "commit" => {
            commit_ohne_hooks(args.iter(), umfeld.angehaengt).then_some(Code::CommitNoVerify)
        }
        // They run no hook at all (decisions of the owner of the contract, 14.12.2026 and 15.12.2026): send-pack, http-push
        // and the remote helpers of curl (which push with `send-pack --stateless-rpc`) push without `pre-push`, commit-tree
        // makes a commit without `pre-commit`.
        "send-pack" | "http-push" | "remote-http" | "remote-https" | "remote-ftp"
        | "remote-ftps" => Some(Code::NoVerify),
        "commit-tree" => Some(Code::CommitNoVerify),
        // `for-each-repo` runs git with the words after its options in each repository of a list (form B8 of a review of
        // stage 9a): they are the words of a git call. A nested `for-each-repo` is unclear, so the check stays linear.
        "for-each-repo" => {
            let mut r = args;
            while let Some((w, danach)) = r.split_first() {
                let t = &*w.text;
                if t == "--config" {
                    r = danach.get(1..).unwrap_or_default();
                } else if t.starts_with("--config=") || t == "--keep-going" {
                    r = danach;
                } else {
                    if t == "--" {
                        r = danach;
                    }
                    break;
                }
            }
            if r.iter().any(|w| w.text == "for-each-repo") {
                Some(Code::Unklar)
            } else {
                git_aufruf(r, umfeld)
            }
        }
        "push" => {
            let mut ergebnis = None;
            for wort in args {
                if ist_no_verify(&ohne_caret(&wort.text)) {
                    ergebnis = hoeher(ergebnis, Some(Code::NoVerify));
                } else if erweitert(&wort.text) || wort.text.starts_with('@') || wort.frei {
                    ergebnis = hoeher(ergebnis, Some(Code::Unklar));
                }
            }
            hoeher(ergebnis, umfeld.angehaengt.then_some(Code::Unklar))
        }
        _ => None,
    }
}

/// The last path part of `wort` after the last `/` or `\`, with `backtick` also after the last `` ` ``; as `rsplit(..).next()`
/// with these characters. A byte loop with plain comparisons: the search for a set of characters is slow in a build without
/// optimisation, and the stage runs this for every word (contract section 14, G4; 8 MiB of command text went over the limit of
/// the timing test).
fn letzter_teil(wort: &str, backtick: bool) -> &str {
    let anfang = wort
        .as_bytes()
        .iter()
        .rposition(|&c| c == b'/' || c == b'\\' || (backtick && c == b'`'))
        .map_or(0, |i| i + 1);
    &wort[anfang..]
}

/// `$`, `` ` `` or `%` in `text`, characters the shell or `cmd` expands; a byte loop for the same reason as [`letzter_teil`].
fn erweitert(text: &str) -> bool {
    text.bytes().any(|c| c == b'$' || c == b'`' || c == b'%')
}

/// The program of a subcommand with a dash: the last path part is `git-<unterbefehl>` or `git-<unterbefehl>.exe` (`git-` in
/// small letters, `.exe` in any case) with a known subcommand. git starts such a program as that subcommand (the programs of
/// `git --exec-path` are links to git). Another program `git-<name>` is no git call (decision of the owner of the contract,
/// 14.12.2026; a script is a way of OPEN 4). alt: `git-` in any case.
fn git_mit_bindestrich(wort: &str) -> Option<&'static str> {
    bindestrich_teile(wort).and_then(|(anfang, u)| (anfang == "git-").then_some(u))
}

/// A last path part `git-<unterbefehl>` (also `.exe`) with `git-` in another case, such as `Git-status`: git compares `git-`
/// with its case, so on a file system without case the link of the exec folder runs as plain `git` with the words after it
/// (decision of the owner of the contract, 15.12.2026).
fn git_in_anderer_schreibweise(wort: &str) -> bool {
    bindestrich_teile(wort).is_some_and(|(anfang, _)| anfang != "git-")
}

/// The start `git-` (in any case) and the known subcommand of the last path part of `wort`.
fn bindestrich_teile(wort: &str) -> Option<(&str, &'static str)> {
    // without `-` there is no `git-`; the search for one byte is fast in every build, and most words have none
    if !wort.as_bytes().contains(&b'-') {
        return None;
    }
    let letzter = letzter_teil(wort, true);
    let anfang = letzter
        .get(..4)
        .filter(|a| a.eq_ignore_ascii_case("git-"))?;
    let rest = &letzter[4..];
    let ohne_exe = match rest.len().checked_sub(4) {
        Some(n) if rest.as_bytes()[n..].eq_ignore_ascii_case(b".exe") => &rest[..n],
        _ => rest,
    };
    UNTERBEFEHLE
        .binary_search(&ohne_exe)
        .ok()
        .map(|i| (anfang, UNTERBEFEHLE[i]))
}

/// Where a git call stands: the depth of its text, whether it lies in the body of a here document, and whether the shell adds
/// words after the words of the call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Umfeld {
    tiefe: u8,
    rumpf: bool,
    /// `xargs` stood before the git call: it adds words from its input after them, so the call has unknown words at its end.
    angehaengt: bool,
}

/// The name `alias.<name>` in any case.
fn ist_alias(name: &str) -> bool {
    name.get(..6)
        .is_some_and(|a| a.eq_ignore_ascii_case("alias."))
}

/// The value of an alias (form B7 of a review of stage 9a): git runs it as the words of a git call, or with `!` at its start as
/// a command of the shell, also under the name of a known subcommand that this system lacks (`flow`). It is checked like a
/// text that the shell reads again.
fn alias_pruefen(wert: &str, umfeld: Umfeld) -> Option<Code> {
    let codes = match wert.strip_prefix('!') {
        Some(befehl) => innen(befehl, umfeld.tiefe, umfeld.rumpf),
        None => innen(&format!("git {wert}"), umfeld.tiefe, umfeld.rumpf),
    };
    hoeher(codes.sicher, codes.vermutet)
}

/// An alias in the value of `-c` (`alias.<name>=<wert>`, see [`alias_pruefen`]) or of `--config-env` (`alias.<name>=<variable>`,
/// whose value is not known: unclear).
fn alias_im_wert(config_env: bool, zuweisung: &str, umfeld: Umfeld) -> Option<Code> {
    let (name, wert) = zuweisung.split_once('=').unwrap_or((zuweisung, ""));
    if !ist_alias(name) {
        return None;
    }
    if config_env {
        Some(Code::Unklar)
    } else {
        alias_pruefen(wert, umfeld)
    }
}

/// The codes of a command. `sicher` comes from the rules that read the words. `vermutet` comes from the rules that guess at
/// words the stage cannot read (a text beyond [`TIEFE`], a program word with characters of the shell); [`ab_rang_2`] takes it
/// from the reading that bash takes, and never from the body of a here document, which the shell reads as data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Codes {
    sicher: Option<Code>,
    vermutet: Option<Code>,
}

impl Codes {
    /// Both codes of `andere` too, each the higher one.
    fn dazu(&mut self, andere: Codes) {
        self.sicher = hoeher(self.sicher, andere.sicher);
        self.vermutet = hoeher(self.vermutet, andere.vermutet);
    }
}

/// Whether `text` holds `muster` (ASCII) in any case.
fn enthaelt(text: &str, muster: &str) -> bool {
    text.as_bytes()
        .windows(muster.len())
        .any(|w| w.eq_ignore_ascii_case(muster.as_bytes()))
}

/// The check of a text that the shell reads again (a word in quotes or with `\`, the words of `eval`): one level deeper, down
/// to [`TIEFE`]. Beyond it a text that holds `push` is unclear (fail closed); so is one that holds `git` and `commit`,
/// `config` or `hooksPath` (form B6 of a review of stage 9a: `bash -c` three times with `git commit -n` inside), but outside
/// the body of a here document only. alt: beyond [`TIEFE`] only `push` counted.
fn innen(text: &str, tiefe: u8, rumpf: bool) -> Codes {
    if tiefe < TIEFE {
        return ab_rang_2(text, tiefe + 1, rumpf);
    }
    let git = enthaelt(text, "git")
        && ["commit", "config", "hookspath"]
            .iter()
            .any(|m| enthaelt(text, m));
    Codes {
        sicher: enthaelt_push(text).then_some(Code::Unklar),
        vermutet: (git && !rumpf).then_some(Code::Unklar),
    }
}

/// The last path part of `wort`, without `.exe` in any case.
fn programmname(wort: &str) -> &str {
    let letzter = letzter_teil(wort, false);
    match letzter.len().checked_sub(4) {
        Some(n)
            if letzter
                .get(n..)
                .is_some_and(|e| e.eq_ignore_ascii_case(".exe")) =>
        {
            &letzter[..n]
        }
        _ => letzter,
    }
}

/// The words before the program of a command that leave the place of the program to the word after them: programs that start
/// another program and keywords of the shell. An assignment and an option (`-u x` of `sudo` aside) count as well.
const VOR_DEM_PROGRAMM: [&str; 19] = [
    "!", "builtin", "command", "do", "doas", "elif", "else", "env", "exec", "if", "nice", "nohup",
    "sudo", "then", "time", "until", "while", "xargs", "{",
];

/// An assignment `<name>=<wert>` before the program.
fn ist_zuweisung(wort: &str) -> bool {
    wort.split_once('=').is_some_and(|(n, _)| {
        n.bytes().next().is_some_and(|c| !c.is_ascii_digit()) && n.bytes().all(namenszeichen)
    })
}

/// A word that names what stage 9a checks: `push` or `commit`, `--no-verify` or a start of it with at least 8 characters, or a
/// value that sets a name of [`hookpfad_name`] (also with `^` of `cmd`).
fn umgehungswort(wort: &str) -> bool {
    let t = ohne_caret(wort);
    t.eq_ignore_ascii_case("push")
        || t.eq_ignore_ascii_case("commit")
        || ist_no_verify(&t)
        || setzt_hookpfad(&t).is_some()
}

/// A brace expansion that names what stage 9a checks, such as `{git,push,--no-verify}`.
fn klammer_mit_umgehung(wort: &str) -> bool {
    wort.contains('{')
        && wort.contains(',')
        && ["push", "commit", "no-verify", "hookspath"]
            .iter()
            .any(|m| enthaelt(wort, m))
}

/// A builtin that reads its words as one text of the shell: `eval` of the shell, `Invoke-Expression` and `iex` of PowerShell.
fn ist_eval(wort: &str) -> bool {
    wort == "eval"
        || wort.eq_ignore_ascii_case("invoke-expression")
        || wort.eq_ignore_ascii_case("iex")
}

/// The most git calls in one command that the stage reads. Each reads the words after it, so with many of them the time
/// would grow with their square (`git commit git commit …` in 8 MiB); beyond the bound the command is unclear (fail closed).
const HOECHSTENS_AUFRUFE: usize = 16;

/// Ranks 2 to 5 for the words of one command at depth `tiefe`.
///
/// Three forms put words together as the shell does (form B4 of a review of stage 9a): the words after `eval` (also
/// `Invoke-Expression`, `iex`) are read again as one text, joined by spaces; a word with a `\` outside quotes is read again like
/// a word in quotes (`sh -c git\ commit\ -n`); a git call after `xargs` has unknown words at its end ([`Umfeld::angehaengt`]).
fn befehl_pruefen(befehl: &[Wort], tiefe: u8, rumpf: bool) -> Codes {
    let mut codes = Codes::default();
    let mut ergebnis = None;
    let mut angehaengt = false;
    // Form B10 of a review of stage 9a (decision of the owner of the contract, 15.12.2026): a program word that the shell
    // expands (`$x`, `/usr/bin/gi?`, `{git,push,--no-verify}`, `` g`it `` of PowerShell) may become git; it is unclear when a
    // later word is `push`, `commit` or an option of [`umgehungswort`], and in its own text for a brace expansion.
    let mut programmstelle = true;
    let mut programm_frei = false;
    // Form B11 of a review of stage 9a: `Start-Process` of PowerShell (also `saps`, and `start` of `cmd`) takes the words of
    // git in `-ArgumentList`, before or after the word of git, so a git call in such a command is unclear.
    let start = befehl.first().is_some_and(|w| {
        ["start-process", "saps", "start"]
            .iter()
            .any(|n| w.text.eq_ignore_ascii_case(n))
    });
    // Only the first `eval` of a command joins its words: a later one is a part of them, so the time stays linear.
    let mut eval_gelesen = false;
    let mut aufrufe = 0_usize;
    for (i, wort) in befehl.iter().enumerate() {
        let rest = &befehl[i + 1..];
        let mut vermutet = programm_frei && umgehungswort(&wort.text);
        if programmstelle {
            let zuweisung = ist_zuweisung(&wort.text);
            if wort.frei && !zuweisung {
                programm_frei = true;
                vermutet |= klammer_mit_umgehung(&wort.text);
            }
            programmstelle =
                zuweisung || wort.text.starts_with('-') || VOR_DEM_PROGRAMM.contains(&&*wort.text);
        }
        if vermutet && !rumpf {
            codes.vermutet = Some(Code::Unklar);
        }
        let umfeld = Umfeld {
            tiefe,
            rumpf,
            angehaengt,
        };
        // `^` of `cmd` leaves the word (`g^it`), and zsh replaces `=git` by the path of git.
        let wie_git = |t: &str| {
            let t = ohne_caret(t);
            ist_git(&t)
                || git_in_anderer_schreibweise(&t)
                || t.strip_prefix('=').is_some_and(ist_git)
        };
        let git = wie_git(&wort.text) || wort.roh.as_deref().is_some_and(wie_git);
        let bindestrich = if git {
            None
        } else {
            git_mit_bindestrich(&wort.text)
                .or_else(|| wort.roh.as_deref().and_then(git_mit_bindestrich))
        };
        if git || bindestrich.is_some() {
            aufrufe += 1;
            if aufrufe > HOECHSTENS_AUFRUFE {
                codes.sicher = hoeher(hoeher(codes.sicher, ergebnis), Some(Code::Unklar));
                return codes;
            }
        }
        if git {
            ergebnis = hoeher(ergebnis, git_aufruf(rest, umfeld));
            if start {
                ergebnis = hoeher(ergebnis, Some(Code::Unklar));
            }
        } else if let Some(u) = bindestrich {
            let config = rest
                .iter()
                .any(|w| nennt_worktree_config(&w.text))
                .then_some(Code::Hookpfad);
            ergebnis = hoeher(
                ergebnis,
                hoeher(config, unterbefehl_pruefen(u, rest, umfeld)),
            );
        }
        if wort.zitiert || wort.roh.is_some() {
            codes.dazu(innen(&wort.text, tiefe, rumpf));
        }
        if !eval_gelesen && ist_eval(&wort.text) {
            eval_gelesen = true;
            let worte: Vec<&str> = rest.iter().map(|w| &*w.text).collect();
            codes.dazu(innen(&worte.join(" "), tiefe, rumpf));
        }
        // Most words end otherwise; the test of the last letters first keeps the time of 8 MiB in the limit.
        let ende = |muster: &[u8]| {
            let t = wort.text.as_bytes();
            t.len() >= muster.len() && t[t.len() - muster.len()..].eq_ignore_ascii_case(muster)
        };
        angehaengt |= !angehaengt
            && (ende(b"xargs") || ende(b".exe"))
            && programmname(&wort.text).eq_ignore_ascii_case("xargs");
    }
    codes.sicher = hoeher(codes.sicher, ergebnis);
    codes
}

/// Ranks 2 to 5 for a text at depth `tiefe`; with `rumpf` it lies in the body of a here document. A text with a comment or a
/// here document is read twice, as plain characters and as bash reads them ([`Lesart::bash`]): the higher [`Codes::sicher`]
/// counts, so the second reading weakens no check, and [`Codes::vermutet`] comes from the second reading only, also that of a
/// deeper level.
fn ab_rang_2(text: &str, tiefe: u8, rumpf: bool) -> Codes {
    let mut codes = Codes::default();
    let erste = zerlegen_mit(text, Lesart::default(), &mut |befehl, im_rumpf| {
        codes.dazu(befehl_pruefen(befehl, tiefe, rumpf || im_rumpf));
    });
    let mut offen = erste.offen;
    if erste.bash_anders {
        codes.vermutet = None;
        let bash = Lesart {
            bash: true,
            ..Lesart::default()
        };
        let zweite = zerlegen_mit(text, bash, &mut |befehl, im_rumpf| {
            codes.dazu(befehl_pruefen(befehl, tiefe, rumpf || im_rumpf));
        });
        offen |= zweite.offen;
    }
    if offen && enthaelt_push(text) {
        codes.sicher = hoeher(codes.sicher, Some(Code::Unklar));
    }
    codes
}

/// The characters that the shell removes inside a name: quotes and `\`, `^` of `cmd` and the backtick of PowerShell.
const IM_NAMEN: [char; 5] = ['\'', '"', '\\', '^', '`'];

/// The push stage over the command of a call of the class `shell`. `None`: the gate goes on with its stage 10.
///
/// Rank 1 reads the text a second time without the characters of [`IM_NAMEN`] (form B9 of a review of stage 9a: `export
/// G''IT_DIR=/x`, `export G\IT_DIR=/x`); the higher code counts. A text without `_` holds no name of rank 1 either way.
#[must_use]
pub fn pruefe_befehl(befehl: &str) -> Option<Code> {
    let mut erster = rang_1(befehl);
    // One search per character: the search for one character is fast in every build, that for a set of them is not in a
    // build without optimisation (8 MiB of `GIT_DIR ` went over the limit of the timing test).
    if erster != Some(Code::GitConfigEnv)
        && befehl.contains('_')
        && IM_NAMEN.iter().any(|&c| befehl.contains(c))
    {
        let ohne: String = befehl.chars().filter(|c| !IM_NAMEN.contains(c)).collect();
        erster = hoeher(erster, rang_1(&ohne));
    }
    if erster == Some(Code::GitConfigEnv) {
        return erster;
    }
    let codes = ab_rang_2(befehl, 1, false);
    hoeher(erster, hoeher(codes.sicher, codes.vermutet))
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
            frei: false,
            doppelt: false,
        }
    }

    fn r<'a>(text: &'a str, roh: &str) -> Wort<'a> {
        Wort {
            text: Cow::Borrowed(text),
            roh: Some(roh.to_owned()),
            zitiert: false,
            frei: false,
            doppelt: false,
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

    /// The flags of the expansion: `frei` only outside quotes and without `\`, `doppelt` only for `$` and `` ` `` inside `"…"`.
    #[test]
    fn zeichen_der_expansion() {
        let z = zerlegen("a$b 'c$d*' \"e$f*\" g\\$h {i *j ?k [l `m` \"n`o`\" \"\\$p\" q");
        // The text in backticks is a command of its own, which ends first. alt: `` `m` `` was one word of the command.
        assert_eq!(z.befehle[0], vec![w("m", false)]);
        let flags: Vec<(&str, bool, bool)> = z.befehle[1]
            .iter()
            .map(|w| (&*w.text, w.frei, w.doppelt))
            .collect();
        assert_eq!(
            flags,
            [
                ("a$b", true, false),
                ("c$d*", false, false),
                ("e$f*", false, true),
                ("g$h", false, false),
                ("{i", true, false),
                ("*j", true, false),
                ("?k", true, false),
                ("[l", true, false),
                ("", true, false),
                ("n`o`", false, true),
                ("$p", false, false),
                ("q", false, false),
            ]
        );
        // A word whose first character marks it starts there, and the piece before a quote stays in the same word.
        let z = zerlegen("$x'y' a\"$\"");
        assert_eq!(z.befehle[0].len(), 2);
        assert!(z.befehle[0][0].frei && z.befehle[0][0].zitiert);
        assert!(z.befehle[0][1].doppelt && !z.befehle[0][1].frei);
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
            // Decision of the owner of the contract, 14.12.2026: another git folder or work tree in the environment.
            "GIT_COMMON_DIR=/tmp/beispiel git commit -m x",
            "GIT_DIR=/tmp/beispiel/.git git commit -m x",
            "GIT_WORK_TREE=/tmp/beispiel git commit -m x",
            "export GIT_COMMON_DIR=/tmp/beispiel; git commit -m x",
            "env GIT_DIR=x git push",
            "env -i git_dir=x git push",
            "$env:GIT_WORK_TREE = 'x'; git commit -m y",
            "set GIT_DIR=x",
            "x=1 GIT_DIR=y ls",
            "a;GIT_COMMON_DIR\t=x git status",
            // The global options that name another git folder or work tree, also without their value.
            "git --git-dir=x status",
            "git --git-dir x commit -m y",
            "git --work-tree=/tmp/beispiel commit -m x",
            "git --work-tree y push",
            "git --no-pager --git-dir=x push --no-verify",
            "git --git-dir",
            "/usr/bin/git --work-tree=x status",
            // Decision of the owner of the contract, 14.12.2026: another exec folder, which git puts before PATH for the hook.
            "GIT_EXEC_PATH=/tmp/beispiel git push origin main",
            "export git_exec_path=/tmp/beispiel; git push",
            "env GIT_EXEC_PATH = /tmp/beispiel git commit -m x",
            "$env:GIT_EXEC_PATH='C:\\x'; git push",
            "git --exec-path=/tmp/beispiel push origin main",
            "git --exec-path= commit -m x",
            "git -C sub --exec-path=x status",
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
            "GIT_AUTHOR_NAME=Beispiel git commit -m x",
            "echo $GIT_DIR",
            "unset GIT_DIR",
            "GIT_DIRS=x git status",
            "GIT_DIR_X=1 ls",
            "MYGIT_DIR=x git status",
            "GIT_DI=x",
            "git -C /tmp/beispiel commit -m x",
            "git log --work-tree",
            "git --exec-path",
            "git --exec-path status",
            "echo $GIT_EXEC_PATH",
            "GIT_EXEC_PATHS=x git status",
            "git log --exec-path=x",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
        // Another option with the same start is no option of rank 1 but an unknown one.
        assert_eq!(p("git --git-directory=x status"), Some(Code::Unklar));
    }

    /// Decision of the owner of the contract, 15.12.2026: the other forms that set a name of rank 1 count like an assignment;
    /// a mention the stage cannot read as reading or unsetting is unclear.
    #[test]
    fn rang_1_weitere_formen() {
        for b in [
            "GIT_DIR+=/tmp/beispiel/.git git commit -m y",
            "env GIT_DIR'=/tmp/beispiel/.git' git commit -m y",
            "env \"GIT_DIR\"=/tmp/beispiel/.git git commit -m y",
            ": ${GIT_DIR:=/tmp/beispiel/.git}; export GIT_DIR; git commit -m y",
            ": ${GIT_WORK_TREE=/tmp/beispiel}; git commit -m y",
            "read -r GIT_DIR <<< /tmp/beispiel/.git; export GIT_DIR; git commit -m y",
            "export GIT_DIR; git push",
            "declare -x GIT_COMMON_DIR",
            "printf -v GIT_EXEC_PATH %s /tmp/beispiel",
            "x; mapfile GIT_DIR < f",
            "[Environment]::SetEnvironmentVariable('GIT_DIR','x')",
            "Set-Item env:GIT_DIR x",
            "New-Item -Path env:GIT_EXEC_PATH -Value x",
            "setx GIT_DIR x",
            "a && read GIT_WORK_TREE",
        ] {
            assert_eq!(p(b), Some(Code::GitConfigEnv), "{b}");
        }
        for b in [
            "GIT_WORK_TREE",
            "GIT_COMMON_DIR x=1",
            "git commit -m \"GIT_DIR erklaert\"",
            "cp a /tmp/GIT_DIR/b",
            "unset GIT_DIR GIT_WORK_TREE; f GIT_COMMON_DIR",
        ] {
            assert_eq!(p(b), Some(Code::Unklar), "{b}");
        }
        for b in [
            "echo ${GIT_DIR}",
            "echo ${GIT_DIR:-leer} ${#GIT_WORK_TREE} ${!GIT_COMMON_DIR}",
            "echo %GIT_DIR%",
            "echo $env:GIT_DIR; echo ${env:GIT_EXEC_PATH}",
            "unset GIT_DIR GIT_WORK_TREE",
            "env -u GIT_DIR -u GIT_EXEC_PATH git status",
            "env --unset=GIT_DIR git status",
            "git status; unset GIT_COMMON_DIR",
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
            // Decision of the owner of the contract, 14.12.2026: ways that remove or move core.hooksPath without naming it.
            "git config --worktree --remove-section core",
            "git config --worktree --rename-section core kern",
            "git config --rename-section alt CORE",
            "git config --remove-section include",
            "git config --remove-section includeIf.gitdir:/x/",
            "git config --worktree remove-section core",
            "git config rename-section core kern",
            "git config extensions.worktreeConfig false",
            "git config --unset EXTENSIONS.WORKTREECONFIG",
            "git -c extensions.worktreeConfig=false commit -m x",
            "git log --grep extensions.worktreeConfig",
            "git config --worktree --edit",
            "git config -e",
            "git config --worktree -le",
            "git config edit",
            "git config --worktree edit",
            "git config -f .git/config user.name x",
            "git config --file ../.git/worktrees/x/config.worktree user.name x",
            "git config --file=.git/CONFIG user.name x",
            "git config -f.git/config user.name x",
            "git config -fconfig user.name x",
            "git config -zf config --list",
            "git config --file C:\\r\\.git\\config user.name x",
            "git config -fC:\\r\\.git\\config user.name x",
            "git-config --worktree --remove-section core",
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
            "git config --remove-section user",
            "git config --rename-section alt neu",
            "git config --remove-section core.x",
            "git config remove-section corex",
            "git config user.name core",
            "git config --get-regexp core",
            "git config user.name edit",
            "git config --get user.email",
            "git config -l",
            "git config --list --show-origin",
            "git config -f .gitmodules submodule.x.url y",
            "git config --file=a/config.x user.name x",
            "git config -f",
            "git config --file",
            "git log extensions.worktree",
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
            "git --namespace=x --no-pager push --no-verify",
            "git --bare -p -P --paginate --no-replace-objects --literal-pathspecs --glob-pathspecs \
             --noglob-pathspecs --icase-pathspecs --no-optional-locks --exec-path push --no-verify",
            "git --namespace z --namespace=b push --no-verify",
            "sh -c 'git push --no-verify'",
            "echo git push --no-verify",
            // Decision of the owner of the contract, 14.12.2026: send-pack pushes without the hook pre-push.
            "git send-pack origin main",
            "git -C x send-pack ../ziel.git HEAD:refs/heads/main",
            "/usr/lib/git-core/git-send-pack ziel main",
            // Decision of the owner of the contract, 14.12.2026: http-push like send-pack.
            "git http-push https://beispiel.invalid/r.git main",
            "git -C x http-push --all ziel",
            "/usr/lib/git-core/git-http-push ziel main",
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
            // Decision of the owner of the contract, 14.12.2026: a character the shell expands outside quotes.
            "git push origin {--no-verify,main}",
            "git push origin refs/heads/*:refs/heads/*",
            "git push origin feature/?",
            "git push origin [x]",
            "git push \"$ZIEL\"",
            "git push '$ZIEL'",
            "git-push origin $x",
        ] {
            assert_eq!(p(b), Some(Code::Unklar), "{b}");
        }
        for b in [
            "echo 'a",
            "ls x\\",
            "git",
            "git -C",
            "git push origin 'feature/*'",
            "git push origin \"[x]\"",
            "git push origin \\*",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    /// Decision of the owner of the contract, 15.12.2026 (alt: 14.12.2026, unclear): a value of `-c` or `--config-env` the shell
    /// may change counts as `core.hooksPath`, with
    /// any subcommand; a value of rank 2 keeps rank 2.
    #[test]
    fn werte_der_befehlsebene_mit_ersetzung() {
        for b in [
            "git -c \"user.name=$(cat datei)\" commit -m x",
            "git -c $x commit -m y",
            "git -c core.$x=/tmp/leer status",
            "git -c 'a.b=`id`' log",
            "git -c a.b=%WERT% push",
            "git --config-env=a.b=$X status",
            "git --config-env \"$N=WERT\" log",
            "git -c {core.hooksPath=/tmp/leer,-c,a.b=c} commit -m x",
            "git -c a.b=* status",
            "git -c x=1 -c \"$y\" fetch",
            "x=core.hooksPath=/tmp/beispiel; git -c \"$x\" push origin main",
            "git --config-env=\"$n\" status",
            "git -c core.hooks^Path=/tmp/leer commit -m x",
        ] {
            assert_eq!(p(b), Some(Code::Hookpfad), "{b}");
        }
        assert_eq!(p("git -c core.hooksPath=$x push"), Some(Code::Hookpfad));
        for b in [
            "git -c user.name=Beispiel commit -m x",
            "git -c 'user.name=Name mit Leerraum' log",
            "git --config-env=a.b=WERT status",
            "git commit -m \"$x\"",
        ] {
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
            "/usr/lib/git-core/git-commit -n -m x",
            "git commit-tree -n",
            "git commit-tree HEAD^{tree} -m x",
            "git -C x commit-tree t -p HEAD -m x",
            "git-commit-tree t -m x",
            "C:\\Git\\libexec\\git-core\\git-commit.EXE -n",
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
            "git commit -m \"git status\"",
            "git-commit -m x",
            "git update-ref refs/heads/x HEAD",
            "git -C x commit -m y",
            "GIT_AUTHOR_NAME=Beispiel git commit -m x",
            "cat notes/git-commit.md",
            "git-frobnicate -n",
            "ls git-core",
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

    /// Decision of the owner of the contract, 14.12.2026: a word the shell expands may become `-n`; the value of `-m`, `-F` or
    /// `--message`, a word in quotes without `$` and a word after `--` stay allowed.
    #[test]
    fn rang_5_woerter_der_shell() {
        for b in [
            "git commit {-n,-m} x",
            "git commit `printf -- -n` -m x",
            "git commit $'-n' -m x",
            "git commit -? -m x",
            "git commit $x",
            "git commit \"$x\" -m y",
            "git commit -m x \"`echo -n`\"",
            "git commit -m $x",
            "git commit -m x *",
            "git commit --message $x",
            "git commit -am {a,-n}",
            "git commit -m\"$x\"",
        ] {
            assert_eq!(p(b), Some(Code::CommitNoVerify), "{b}");
        }
        for b in [
            "git commit -m \"Text mit [x]\"",
            "git commit -m 'Text mit $x und {a,b}'",
            "git commit -m \"$(cat datei)\"",
            "git commit -m \"$x\"",
            "git commit -F \"$f\"",
            "git commit --message \"$x\"",
            "git commit -am \"$x\"",
            "git commit \"[x]\"",
            "git commit -- $x {a,b} *",
            "git commit -m \\$x",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    /// The probes of a review of stage 9a (decisions of the owner of the contract, 15.12.2026), each with its code.
    #[test]
    fn befunde_eines_reviews() {
        for (b, code) in [
            ("git config --worktree --remove-sec core", Code::Hookpfad),
            (
                "git config --worktree --rename-sec core kern",
                Code::Hookpfad,
            ),
            ("git config --worktree --ed", Code::Hookpfad),
            ("git config --fil .git/config core.x y", Code::Hookpfad),
            (
                "git config --fil=.git/config.worktree a.b c",
                Code::Hookpfad,
            ),
            (
                "git config --worktree --remove-sec^tion core",
                Code::Hookpfad,
            ),
            (
                "x=core.hooksPath=/tmp/beispiel; git -c \"$x\" push origin main",
                Code::Hookpfad,
            ),
            ("git -c $x commit -m y", Code::Hookpfad),
            (
                "k=core; git config --worktree --remove-section \"$k\"",
                Code::Hookpfad,
            ),
            ("git config $k false", Code::Hookpfad),
            (
                "GIT_DIR+=/tmp/beispiel/.git git commit -m y",
                Code::GitConfigEnv,
            ),
            (
                "env GIT_DIR'=/tmp/beispiel/.git' git commit -m y",
                Code::GitConfigEnv,
            ),
            (
                "env \"GIT_DIR\"=/tmp/beispiel/.git git commit -m y",
                Code::GitConfigEnv,
            ),
            (
                ": ${GIT_DIR:=/tmp/beispiel/.git}; export GIT_DIR; git commit -m y",
                Code::GitConfigEnv,
            ),
            (
                "read -r GIT_DIR <<< /tmp/beispiel/.git; export GIT_DIR; git commit -m y",
                Code::GitConfigEnv,
            ),
            ("git commit -m \"$(echo '\"')\" -n #'", Code::CommitNoVerify),
            (
                "printf 'push refs/heads/main:refs/heads/main\\n\\n' | git remote-https origin https://example.invalid/r.git",
                Code::NoVerify,
            ),
            (
                "git-remote-https origin https://example.invalid/r.git",
                Code::NoVerify,
            ),
            (
                "git remote-http origin http://example.invalid/r.git",
                Code::NoVerify,
            ),
            (
                "git remote-ftps origin ftps://example.invalid/r.git",
                Code::NoVerify,
            ),
            (
                "git http-push https://example.invalid/r.git main",
                Code::NoVerify,
            ),
            (
                "/usr/lib/git-core/Git-status push --no-verify origin main",
                Code::NoVerify,
            ),
            ("Git-commit commit -n", Code::CommitNoVerify),
            ("set X=-n & git commit %X% -m y", Code::CommitNoVerify),
            ("$a = @('-n'); git commit @a -m y", Code::CommitNoVerify),
            ("$a = @('--no-verify'); git push origin @a", Code::Unklar),
            ("git push --no-ver^ify origin main", Code::NoVerify),
            ("git commit --no-ver^ify -m x", Code::CommitNoVerify),
            ("git commit -^n -m x", Code::CommitNoVerify),
            // An unquoted substitution in the place of an option or as a value stays unclear.
            ("git commit $(printf -- -n) -m x", Code::CommitNoVerify),
            ("git commit -m $(cat datei)", Code::CommitNoVerify),
            // A substitution without a sure end is free: `case` and an open here document.
            (
                "git commit -m \"$(case a in a) echo x;; esac)\"",
                Code::CommitNoVerify,
            ),
            (
                "git commit -m \"$(cat <<'EOF'\nText\n)\"",
                Code::CommitNoVerify,
            ),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
    }

    /// The usual form of the harnesses (W9) must pass: a here document in a substitution in double quotes, with quotes, `?`,
    /// `*`, an apostrophe and brackets in the text, and the forms of -F and --message.
    #[test]
    fn befunde_eines_reviews_uebliche_formen() {
        for b in [
            "git commit -m \"$(cat <<'EOF'\nExplain \"why?\" here\nEOF\n)\"",
            "git commit -m \"$(cat <<'EOF'\nMatch \"*.rs\" and [x]\n\nIt's done (a) and b)\nEOF\n)\"",
            "git commit -m \"$(cat <<-EOF\n\tTabs vor dem Wort\n\tEOF\n)\"",
            "git commit -m \"$(cat <<\"EOF\"\n# keine Zeile eines Kommentars\nEOF\n)\" -m \"$(date)\"",
            "git commit --message \"$(printf '%s' \"a)b\")\"",
            "git commit -F \"$(mktemp)\"",
            "git commit -m \"$(echo $((1 + 2)))\"",
            "git commit -m \"$(git log -1 --format=%s)\"",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    #[test]
    fn ende_einer_ersetzung() {
        let ende = |t: &str| ersetzung_ende(t.as_bytes(), 0);
        assert_eq!(ende("a)"), Some(1));
        assert_eq!(ende("echo ')' \")\" `)`)x"), Some(16));
        assert_eq!(ende("(a) $(b))"), Some(8));
        assert_eq!(ende("a # )\n)"), Some(6));
        assert_eq!(ende("a#)"), Some(2));
        assert_eq!(ende("cat <<E\n)\nE\n)"), Some(12));
        assert_eq!(ende("cat <<-'E'\n)\n\t\tE\n)"), Some(17));
        assert_eq!(ende("cat <<E <<F\nE\n)\nF\n)"), Some(18));
        assert_eq!(ende("a \\) b)"), Some(6));
        for offen in [
            "a",
            "a '",
            "cat <<E\n)",
            "cat <<\n)",
            "a # )",
            "case x in x) a;; esac)",
            "a \"",
        ] {
            assert_eq!(ende(offen), None, "{offen}");
        }
        assert_eq!(
            dokument_wort(b"'E O'x y", 0),
            Some((b"E Ox".to_vec(), false, 6))
        );
        assert_eq!(dokument_wort(b"- \\E;", 0), Some((b"E".to_vec(), true, 4)));
        assert_eq!(dokument_wort(b" ;", 0), None);
        assert_eq!(dokument_ende(b"a\nE\nb", 0, b"E", false), Some(3));
        assert_eq!(dokument_ende(b"\tE", 0, b"E", true), Some(2));
        assert_eq!(dokument_ende(b"\tE", 0, b"E", false), None);
        // A word in "…" takes the substitution whole; without an end the word is free.
        let z = zerlegen("a \"$(b ')')\" c");
        assert_eq!(z.befehle[0].len(), 3);
        assert_eq!(z.befehle[0][1].text, "$(b ')')");
        assert!(z.befehle[0][1].doppelt && !z.befehle[0][1].frei);
        let z = zerlegen("a \"$(b\" c");
        assert!(z.befehle[0][1].frei);
    }

    /// Each character with a meaning inside quotes, backticks and words, with a `)` that a wrong reading would take as the end.
    #[test]
    fn ende_einer_ersetzung_je_zeichen() {
        for (text, soll) in [
            // `'…'` to its own end.
            ("'ab)')", 5),
            // Inside `"…"`: `\"`, a backtick section that holds `"`, `$` without `(`, and `$(…)` with its own quotes.
            ("\"a\\\")\")", 6),
            ("\"`\")`\")", 6),
            ("\"$x\")", 4),
            ("\"$(echo \")\")\")", 13),
            // Inside backticks: `` \` ``.
            ("`a\\`)`)", 6),
            // `case` only as a whole word at the start of a word.
            ("cases)", 5),
            ("a case)", 6),
            ("acase )", 6),
            // One `<` is no here document.
            ("a < b\nc)", 7),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), Some(soll), "{text}");
        }
        // The index counts from the start of the text, also from a later start.
        assert_eq!(ersetzung_ende(b"$(a)", 2), Some(3));
        assert_eq!(ersetzung_ende(b"a)", 3), None);
        assert_eq!(dokument_wort(b"<<E\n", 2), Some((b"E".to_vec(), false, 3)));
        assert_eq!(dokument_ende(b"a\nE\nb", 2, b"E", false), Some(3));
        assert_eq!(dokument_ende(b"a\n", 0, b"E", false), None);
    }

    /// `<<<` is a here string without a body: no line behind it hides in the word.
    #[test]
    fn here_string_ohne_rumpf() {
        assert_eq!(ersetzung_ende(b"a <<< b\n)\nb\n)", 0), Some(8));
        assert_eq!(ersetzung_ende(b"a <<<b)", 0), Some(6));
        assert_eq!(
            p("git commit -m \"$(cat <<< x\n)\" -n -m \"\nx\n)\""),
            Some(Code::CommitNoVerify)
        );
        assert_eq!(p("git commit -m \"$(cat <<< x\n)\""), None);
    }

    /// A nested `$(` starts a word, so `case` and a comment right after it count.
    #[test]
    fn verschachtelte_ersetzung_beginnt_ein_wort() {
        for (text, soll) in [
            ("$(case x in x) a;; esac))", None),
            ("\"$(case x in x) a;; esac)\")", None),
            ("$(# )\n))", Some(7)),
            ("\"$(# )\n)\")", Some(9)),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), soll, "{text}");
        }
    }

    /// Decision of the owner of the contract, 15.12.2026: `<<` inside `((` shifts and has no body, so the substitution has no
    /// sure end. A here document outside `((` keeps its end, also in `(…)` and in a substitution in `"…"` inside `((`.
    #[test]
    fn schieben_in_einer_rechnung() {
        for (text, soll) in [
            // The text of `$((…))` starts right after `$(`.
            ("(1<<2))", None),
            ("( (1<<2) ))", None),
            ("((1)<<2)\n2\n)", None),
            ("((case x in x) a;; esac)))", None),
            ("echo $((1<<2)))", None),
            ("echo \"$((1<<2))\")", None),
            ("(1 + 2))", Some(7)),
            ("echo $((1 < 2)); cat <<E\n)\nE\n)", Some(29)),
            ("a; (cat <<E\n)\nE\n))", Some(17)),
            ("(\"$(cat <<E\n)\nE\n)\"))", Some(19)),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), soll, "{text}");
        }
        for b in [
            "git commit -m \"$((1<<2\n))\" -n -m \"\n2\n))\"",
            "git commit -m \"$((1<<2))\"",
        ] {
            assert_eq!(p(b), Some(Code::CommitNoVerify), "{b}");
        }
        assert_eq!(p("git push origin \"$((1<<2))\""), Some(Code::Unklar));
        assert_eq!(p("git commit -m \"$((1 + 2))\""), None);
    }

    /// Decision of the owner of the contract, 15.12.2026: `<<` inside `$[…]` shifts and has no body. The level ends at its own
    /// `]`, also after an index.
    #[test]
    fn schieben_in_eckigen_klammern() {
        for (text, soll) in [
            ("echo $[1<<2])", None),
            ("echo $[a[1]<<2])", None),
            ("$[1 < 2])", Some(8)),
            ("$[a[1])])", Some(8)),
            ("$[1]; cat <<E\n)\nE\n)", Some(18)),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), soll, "{text}");
        }
        assert_eq!(
            p("git commit -m \"$(echo $[1<<2\n])\" -n -m \"\n2\n])\""),
            Some(Code::CommitNoVerify)
        );
        assert_eq!(p("git commit -m \"$(echo $[1+2])\""), None);
    }

    /// Decision of the owner of the contract, 15.12.2026: `<<` inside `${…}` shifts and has no body. A `)`, `#` or `[` inside
    /// has no meaning, quotes and a nested substitution keep theirs.
    #[test]
    fn schieben_in_geschweiften_klammern() {
        for (text, soll) in [
            ("echo ${x:1<<2})", None),
            ("echo ${a[1<<2]})", None),
            ("${x:1})", Some(6)),
            ("${x:-)})", Some(7)),
            ("${x:-[})", Some(7)),
            ("${x# #})", Some(7)),
            ("${x:-'}'})", Some(9)),
            ("${x:-$(echo })})", Some(15)),
            ("${x}; cat <<E\n)\nE\n)", Some(18)),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), soll, "{text}");
        }
        assert_eq!(
            p("git commit -m \"$(echo ${x:1<<2\n})\" -n -m \"\n2\n})\""),
            Some(Code::CommitNoVerify)
        );
        assert_eq!(p("git commit -m \"$(echo ${x:1})\""), None);
    }

    /// Decision of the owner of the contract, 15.12.2026: `#` at the start of a word inside `((` is no comment (zsh reads `##a`
    /// as the code of a character), so the substitution has no sure end. `16#ff` is a number.
    #[test]
    fn raute_in_einer_rechnung() {
        for (text, soll) in [
            ("( ##a ))\n))", None),
            ("( #a ))\n))", None),
            ("(16#ff))", Some(7)),
            ("(1 < 2))", Some(7)),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), soll, "{text}");
        }
        assert_eq!(
            p("git commit -m \"$(( ##a ))\" -n -m \"\n))\""),
            Some(Code::CommitNoVerify)
        );
    }

    /// Decision of the owner of the contract, 15.12.2026: `name[…]` is one index at the place of an assignment and words
    /// elsewhere. What the two readings take differently leaves the substitution without a sure end; other brackets keep theirs.
    #[test]
    fn index_hinter_einem_namen() {
        for (text, soll) in [
            ("a[1<<2\n]=x\n2\n)", None),
            ("a[1<<2]=x)", None),
            ("a_[1<<2]=x)", None),
            ("a\\\n[1<<2\n]=x\n2\n)", None),
            ("a[)]=x)", None),
            ("a[1\n]=x)", None),
            ("a[ #b])\n]=x)", None),
            ("a[b[1] #)\n]=x)", None),
            ("a[ case x in x) y;; esac])", None),
            ("a[1]=x)", Some(6)),
            ("a[b[1]]=x)", Some(9)),
            ("a[b#c])", Some(6)),
            ("a[1 < 2])", Some(8)),
            ("a[1]; cat <<E\n)\nE\n)", Some(18)),
            ("[ x ])", Some(5)),
            ("[[ a =~ (x) ]])", Some(14)),
            ("*.[)", Some(3)),
            ("a$([ x)])", Some(8)),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), soll, "{text}");
        }
        assert_eq!(
            p("git commit -m \"$(a[1<<2\n]=x)\" -n -m \"\n2\n]=x\n)\""),
            Some(Code::CommitNoVerify)
        );
        assert_eq!(p("git commit -m \"$(a[1]=x; echo y)\""), None);
    }

    /// Decision of the owner of the contract, 15.12.2026: bash reads `\'` in `$'…'` as a character, sh as the end, so the
    /// substitution has no sure end. `\\` before the `'` is the end in both.
    #[test]
    fn rueckstrich_in_dollar_anfuehrung() {
        for (text, soll) in [
            ("$'a\\')'x)", None),
            ("$'\\\\\\')'x)", None),
            ("${x:-$'\\'}'})", None),
            ("$'a)')", Some(5)),
            ("$'\\n')", Some(5)),
            ("$'\\\\')", Some(5)),
            ("$'a", None),
            // Without the `$` a `\` has no meaning, and inside `"…"` the `'` has none.
            ("'a\\')", Some(4)),
            ("\"$'\")", Some(4)),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), soll, "{text}");
        }
        assert_eq!(
            p("git commit -m \"$(echo $'\\'')\" -n -m \"')\""),
            Some(Code::CommitNoVerify)
        );
        assert_eq!(p("git commit -m \"$(printf $'a\\n')\""), None);
    }

    /// Decision of the owner of the contract, 15.12.2026: a `"` inside `${…}` inside `"…"` starts a new quote in bash. Inside a
    /// substitution there is no sure end, and in the command itself the word is free.
    #[test]
    fn anfuehrung_in_klammern_in_anfuehrung() {
        for (text, soll) in [
            ("\"${x:-\")\"}\")", None),
            ("\"${x:-${y}\")\"}\")", None),
            ("\"${x:-a}\")", Some(9)),
            ("\"${x:-${y}}\")", Some(12)),
            ("\"${x:-$(echo \"a\")}\")", Some(19)),
            ("\"${x:-`echo \")\"`}\")", Some(18)),
            ("\"a} )\")", Some(6)),
        ] {
            assert_eq!(ersetzung_ende(text.as_bytes(), 0), soll, "{text}");
        }
        for b in [
            "git commit -m \"$(echo \"${x:-\"a\"}\")\"",
            "git commit -m \"${x:-\"a\"}\"",
            "git commit -m \"${x:-${y}\"a\"}\"",
            // Free already before the `${…}`.
            "git commit -m \"$((1<<2))${x:-\"a\"}\"",
            "git commit -m \"${x:-\"'\"}\" -n -m \"'\" #\"",
        ] {
            assert_eq!(p(b), Some(Code::CommitNoVerify), "{b}");
        }
        for b in [
            "git commit -m \"${x:-a}\"",
            "git commit -m \"${x:-${y}}\" -m \"b\"",
            "git commit -m \"a} $x\" -m \"{b\"",
            "git commit -m \"a \\${x\" -m \"b\"",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    /// `<` and `>` end a word like white space, so a redirection glued to a word hides no option (form B1 of a review of
    /// stage 9a). The word after `<<` and `<<<` starts with the next character that is no `<`.
    #[test]
    fn umleitung_am_wort() {
        for (b, code) in [
            ("git push origin main --no-verify>/dev/null", Code::NoVerify),
            ("git push --no-verify</dev/null origin main", Code::NoVerify),
            ("git commit --no-verify>x -m y", Code::CommitNoVerify),
            ("git commit -m y -n2>&1", Code::CommitNoVerify),
            // The target of the redirection is a word of its own: here git reads `/dev/null` as its subcommand.
            ("git>/dev/null push --no-verify", Code::Unklar),
            (
                "git config --worktree --remove-section core>x",
                Code::Hookpfad,
            ),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
        for b in [
            "git push origin main >/dev/null 2>&1",
            "git status>/dev/null",
            "git commit -m x <<<y",
            "git log >log.txt",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
        assert_eq!(
            zerlegen("a>b c<d e<<<f g<<h").befehle,
            vec![vec![
                w("a", false),
                w("b", false),
                w("c", false),
                w("d", false),
                w("e", false),
                w("f", false),
                w("g", false),
                w("h", false)
            ]]
        );
    }

    /// A `\` at the line end joins two lines inside a word, outside quotes and inside `"…"` (form B2 of a review of stage 9a).
    #[test]
    fn rueckstrich_am_zeilenende_im_wort() {
        for (b, code) in [
            ("git push --no-ver\\\nify origin main", Code::NoVerify),
            ("git commit --no-ver\\\nify -m x", Code::CommitNoVerify),
            ("gi\\\nt push --no-verify", Code::NoVerify),
            ("git -c core.hooks\\\nPath=/x commit -m y", Code::Hookpfad),
            ("git push \"--no-ver\\\nify\" origin main", Code::NoVerify),
            ("git \\\npush \\\n--no-verify", Code::NoVerify),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
        assert_eq!(p("git push \\\n origin main"), None);
        assert_eq!(
            zerlegen("a\\\nb \"c\\\nd\" 'e\\\nf'").befehle,
            vec![vec![w("ab", false), w("cd", true), w("e\\\nf", true)]]
        );
    }

    /// A value of `-C` or `--namespace` that the shell expands may bring another global option (form B3 of a review of stage
    /// 9a): unclear. A value in `"…"` stays one word, and `-C` with a plain folder stays allowed.
    #[test]
    fn wert_von_c_aus_der_shell() {
        for b in [
            "git -C {.,-c,core.hooksPath=/leer} commit -m y",
            "x='. -c core.hooksPath=/leer'; git -C $x push origin main",
            "git --namespace $x push origin main",
            "git --namespace=$x push origin main",
            "git -C * status",
        ] {
            assert_eq!(p(b), Some(Code::Unklar), "{b}");
        }
        for b in [
            "git -C \"$x\" commit -m y",
            "git -C sub commit -m y",
            "git --namespace=n push origin main",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    /// Words that the shell puts together (form B4 of a review of stage 9a): the words of `eval` as one text, a word with `\`
    /// before a space, and the words that `xargs` adds after a git call.
    #[test]
    fn woerter_die_die_shell_zusammensetzt() {
        for (b, code) in [
            ("eval \"git commit\" -n -m x", Code::CommitNoVerify),
            ("eval \"git push\" --no-verify", Code::NoVerify),
            ("eval git \"push --no-verify\"", Code::NoVerify),
            ("x=1; eval 'git' commit '-n'", Code::CommitNoVerify),
            ("Invoke-Expression 'git push' '--no-verify'", Code::NoVerify),
            ("sh -c git\\ commit\\ -n\\ -m\\ x", Code::CommitNoVerify),
            ("bash -c git\\ push\\ --no-verify", Code::NoVerify),
            ("printf -- -n | xargs git commit -m x", Code::CommitNoVerify),
            (
                "echo --no-verify | xargs git push origin main",
                Code::Unklar,
            ),
            ("echo x | xargs git config", Code::Hookpfad),
            ("echo push | xargs git", Code::Unklar),
            ("echo -c | xargs git -c", Code::Unklar),
            (
                "echo -n | xargs -0 /usr/bin/git commit -m x",
                Code::CommitNoVerify,
            ),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
        for b in [
            "eval \"git commit\" -m x",
            "eval echo a",
            "eval",
            "echo a | xargs git add",
            "echo a | xargs git commit -m x --",
            "git commit -m x a\\ b",
            "xargs; git commit -m x",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    /// A comment and the body of a here document outside a substitution (form B5 of a review of stage 9a): a quote in them
    /// shifts no later quote, because the stage reads such a text a second time as bash does, and the higher code counts.
    #[test]
    fn kommentar_und_here_dokument() {
        for (b, code) in [
            ("# it's\ngit commit -m 'a b' -n", Code::CommitNoVerify),
            ("# it's\ngit commit -m 'a b' -n # '", Code::CommitNoVerify),
            ("x=1 # it's\ngit commit -m 'a b' -n", Code::CommitNoVerify),
            (
                "cat <<E\nit's\nE\ngit commit -m 'a b' -n",
                Code::CommitNoVerify,
            ),
            (
                "cat <<'E' >/dev/null\n\"\nE\ngit push --no-verify \"x\"",
                Code::NoVerify,
            ),
            (
                "cat <<E <<-F\n'\nE\n'\n\tF\ngit commit -n -m 'a b'",
                Code::CommitNoVerify,
            ),
            // The body is checked as well, since a shell may read it (`bash <<E`); so is a comment in the first reading.
            ("bash <<E\ngit commit -n -m x\nE", Code::CommitNoVerify),
            ("# git commit -n", Code::CommitNoVerify),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
        for b in [
            "cat <<E\n#'\nE\ngit commit -m 'a b'",
            "echo a#b; git commit -m x",
            "git commit -m x # it's",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
        let bash = Lesart {
            bash: true,
            ..Lesart::default()
        };
        let z = zerlegen_als("a #b 'c\nd <<E e\nf '\nE\ng", bash);
        assert_eq!(
            z.befehle,
            vec![
                vec![w("a", false)],
                vec![w("d", false), w("e", false)],
                vec![w("f", false), w("", true)],
                vec![w("g", false)],
            ]
        );
        assert!(!z.offen);
        assert_eq!(zerlegen("a #b").befehle[0].len(), 2);
    }

    /// Backticks (form B12 of a review of stage 9a and a form found with it): bash ends the substitution at the next backtick
    /// without `\` before it, also inside `"…"`, whatever quotes stand inside. The commands in it are checked, and an inner
    /// quote hides no option behind it.
    #[test]
    fn rueckwaertsstriche() {
        for (b, code) in [
            ("echo `git commit -n -m x`", Code::CommitNoVerify),
            ("x=`git push --no-verify`", Code::NoVerify),
            ("echo \"`git commit -n`\"", Code::CommitNoVerify),
            (
                "git commit -m \"`echo \"'\"`\" -n -m \"'\"",
                Code::CommitNoVerify,
            ),
            (
                "git push origin \"`echo \"'\"`\" --no-verify \"'\"",
                Code::NoVerify,
            ),
            // The word is free, so form B10 adds `gate.push_unklar`, which ranks before rank 5.
            ("g`true`it commit -n", Code::Unklar),
            ("echo `echo \\`git commit -n\\``", Code::CommitNoVerify),
            ("echo `echo \\`git push --no-verify\\``", Code::Unklar),
            ("git commit `x -n", Code::CommitNoVerify),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
        for b in [
            "git commit -m \"`date`\"",
            "echo `date`; git status",
            "git commit -m \"a `b` c\" -m \"`d`\"",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
        let mut frei = w("ad", false);
        frei.frei = true;
        assert_eq!(
            zerlegen("a`b \"c`d").befehle,
            vec![vec![w("b", false), w("c", true)], vec![frei]]
        );
        assert_eq!(rueck_ende(b"a\\`b`c", 0), Some(4));
        assert_eq!(rueck_ende(b"a\\`b", 0), None);
    }

    /// An alias defined in the call or with `git config` (form B7 of a review of stage 9a): its value is checked like a git
    /// call, or with `!` at its start like a command of the shell.
    #[test]
    fn wert_eines_alias() {
        for (b, code) in [
            (
                "git -c alias.flow='commit -n' flow -m x",
                Code::CommitNoVerify,
            ),
            (
                "git -c 'alias.flow=commit -n' flow -m x",
                Code::CommitNoVerify,
            ),
            ("git config alias.flow 'commit -n'", Code::CommitNoVerify),
            (
                "git config --global alias.p '!git push --no-verify'",
                Code::NoVerify,
            ),
            ("git config set alias.p 'push --no-verify'", Code::NoVerify),
            ("git --config-env=alias.flow=WERT flow", Code::Unklar),
            ("git --config-env alias.flow=WERT flow", Code::Unklar),
            (
                "git -c alias.x='-c core.hooksPath=/leer commit' x",
                Code::Hookpfad,
            ),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
        for b in [
            "git config alias.st status",
            "git -c alias.st=status status",
            "git config --get alias.flow",
            "git config --unset alias.flow",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
    }

    /// `git for-each-repo` hands the words after its options to git (form B8 of a review of stage 9a).
    #[test]
    fn fuer_jedes_repo() {
        for (b, code) in [
            (
                "git -c x.y=/pfad for-each-repo --config=x.y commit -n -m x",
                Code::CommitNoVerify,
            ),
            (
                "git for-each-repo --config x.y push --no-verify",
                Code::NoVerify,
            ),
            (
                "git for-each-repo --config=x.y --keep-going -- -c core.hooksPath=/x commit",
                Code::Hookpfad,
            ),
            (
                "git for-each-repo --config=x.y for-each-repo --config=x.y commit -n",
                Code::Unklar,
            ),
            ("git for-each-repo --config=x.y --frobnicate", Code::Unklar),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
        assert_eq!(
            p("git for-each-repo --config=maintenance.repo maintenance run --task=gc"),
            None
        );
    }

    /// Quotes, `\`, `^` and the backtick of PowerShell inside a name of rank 1 (form B9 of a review of stage 9a).
    #[test]
    fn rang_1_name_mit_zeichen_der_shell() {
        for b in [
            "export G''IT_DIR=/x",
            "export G\\IT_DIR=/x",
            "export GIT_CONF''IG_COUNT=1",
            "GIT\"_DIR\"=/x git commit -m y",
            "$env:GIT_DI`R='x'",
            "set GIT_DI^R=x",
        ] {
            assert_eq!(p(b), Some(Code::GitConfigEnv), "{b}");
        }
        assert_eq!(p("echo G''IT_DIR"), Some(Code::Unklar));
        assert_eq!(p("git commit -m 'a_b'"), None);
    }

    /// A program word with characters of the shell (form B10 of a review of stage 9a, decision of the owner of the contract,
    /// 15.12.2026): unclear only when a later word is `push`, `commit` or an option that skips or moves the hooks. `^` of `cmd`
    /// in the word of git and `=git` of zsh are git calls.
    #[test]
    fn programmwort_der_shell() {
        for (b, code) in [
            ("x=git; $x commit -n -m y", Code::Unklar),
            ("/usr/bin/gi? push --no-verify", Code::Unklar),
            ("{git,push,--no-verify}", Code::Unklar),
            ("sudo -E $g push origin main", Code::Unklar),
            ("X=1 ${G} -c core.hooksPath=/x log", Code::Unklar),
            ("if $x commit; then :; fi", Code::Unklar),
            ("g`it push --no-verify", Code::NoVerify),
            ("=git push --no-verify", Code::NoVerify),
            ("g^it push --no-verify", Code::NoVerify),
            ("G^I^T commit -n", Code::CommitNoVerify),
        ] {
            assert_eq!(p(b), Some(code), "{b}");
        }
        for b in [
            "$EDITOR datei",
            "$x status",
            "$x commit-graph write",
            "x=$y git commit -m z",
            "ls *.rs; git commit -m x",
            "echo $x push",
            "for f in *.md; do echo $f; done",
        ] {
            assert_eq!(p(b), None, "{b}");
        }
        // In the body of a here document the shell reads data, not a program.
        assert_eq!(p("cat <<E\n* Push the tag\nE"), None);
        assert_eq!(
            p("git commit -m \"$(cat <<'E'\n* Push the tag\nE\n)\""),
            None
        );
    }

    /// `Start-Process` takes the words of git before the word of git (form B11 of a review of stage 9a): unclear.
    #[test]
    fn start_process() {
        for b in [
            "Start-Process -ArgumentList 'push --no-verify' -FilePath git",
            "saps -FilePath git.exe -ArgumentList 'commit','-n'",
            "start git status",
        ] {
            assert_eq!(p(b), Some(Code::Unklar), "{b}");
        }
        assert_eq!(
            p("Start-Process git -ArgumentList 'push --no-verify'"),
            Some(Code::Unklar)
        );
        assert_eq!(p("Start-Process notepad"), None);
    }

    /// Three forms of OPEN 1 of the review of the hook path: a `\` at the line end before `case` or `#` at the start of a word
    /// in `$(…)`, a line end at another level behind an open here document, and `'` in `${…}` in `"…"`. Each has no sure end,
    /// and the word is free.
    #[test]
    fn weitere_formen_ohne_sicheres_ende() {
        for t in [
            &b"\\\n# a ) b\necho ok)"[..],
            &b"\\\ncase x in x) echo;; esac)"[..],
            &b"cat <<E ${x\n}\nE\n)"[..],
            &b"cat <<E \"a\nb\"\nE\n)"[..],
            &b"cat <<E `a\nb`\nE\n)"[..],
            &b"echo \"${x#'a'}\")"[..],
        ] {
            assert_eq!(ersetzung_ende(t, 0), None, "{}", String::from_utf8_lossy(t));
        }
        assert_eq!(ersetzung_ende(b"echo \\\nok)", 0), Some(9));
        assert_eq!(ersetzung_ende(b"echo a\\\n# b)", 0), Some(11));
        assert_eq!(ersetzung_ende(b"cat <<E\n${x}\nE\n)", 0), Some(15));
        assert_eq!(
            p("git commit -m \"${x#'$('}\" -n -m ')'"),
            Some(Code::CommitNoVerify)
        );
        assert_eq!(
            p("git push origin \"${x#'$('}\" --no-verify ')'"),
            Some(Code::Unklar)
        );
        assert_eq!(p("git commit -m \"${x}'\""), None);
    }

    /// A quote of the other kind has no meaning inside `"…"` and inside backticks.
    #[test]
    fn fremde_anfuehrung_ohne_bedeutung() {
        assert_eq!(ersetzung_ende(b"\"'\")", 0), Some(3));
        assert_eq!(ersetzung_ende(b"`'`)", 0), Some(3));
    }

    /// `-u` before a name unsets it only as a word of its own, also as the first word of the command.
    #[test]
    fn rang_1_minus_u_als_wort() {
        assert_eq!(p("-u GIT_DIR x"), None);
        assert_eq!(p("a; -u\tGIT_DIR x"), None);
        assert_eq!(p("env -i -u  GIT_DIR git status"), None);
        assert_eq!(p("env x-u GIT_DIR git status"), Some(Code::Unklar));
        assert_eq!(p("env -u x GIT_DIR git status"), Some(Code::Unklar));
        // The first word counts for its own command only.
        assert_eq!(p("unset GIT_DIR; f GIT_DIR"), Some(Code::Unklar));
        assert_eq!(p("f $GIT_DIR; unset GIT_DIR GIT_WORK_TREE"), None);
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
        // Form B6 of a review of stage 9a: beyond depth 3 a text with `git` and `commit`, `config` or `hooksPath` is unclear
        // too, but not in the body of a here document (alt: only `push` counted there).
        let tief = r#"a "b 'c \"git commit -n\"'""#;
        assert_eq!(p(tief), Some(Code::Unklar));
        assert_eq!(
            p(r#"bash -c "bash -c 'bash -c \"git -c core.hooksPath=/x log\"'""#),
            Some(Code::Unklar)
        );
        assert_eq!(p(&format!("cat <<E\n{tief}\nE")), None);
        assert_eq!(p(r#"a "b 'c \"git log\"'""#), None);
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
        assert!(!ist_git("git-commit"));
        assert_eq!(git_mit_bindestrich("git-commit"), Some("commit"));
        assert_eq!(
            git_mit_bindestrich("/usr/lib/git-core/git-push"),
            Some("push")
        );
        assert_eq!(git_mit_bindestrich("a\\Git-Config.exe"), None);
        assert_eq!(git_mit_bindestrich("a\\GIT-config.Exe"), None);
        assert!(git_in_anderer_schreibweise("a\\GIT-config.Exe"));
        assert!(git_in_anderer_schreibweise("/usr/lib/git-core/Git-status"));
        assert!(!git_in_anderer_schreibweise("/usr/lib/git-core/git-status"));
        assert!(!git_in_anderer_schreibweise("Git-gibtsnicht"));
        assert_eq!(git_mit_bindestrich("git-push.exe"), Some("push"));
        for nein in [
            "git-",
            "git",
            "git-.exe",
            "xgit-push",
            "git-push/x",
            "git-pushx",
            "git-é",
            "gi",
        ] {
            assert_eq!(git_mit_bindestrich(nein), None, "{nein}");
        }
        assert!(
            hook_abschnitt("Core") && hook_abschnitt("INCLUDE") && hook_abschnitt("includeIf.x")
        );
        assert!(
            !hook_abschnitt("core.x") && !hook_abschnitt("includeif") && !hook_abschnitt("cores")
        );
        assert!(git_konfigdatei("config") && git_konfigdatei("a/b\\Config.Worktree"));
        for windows in [
            ".git\\config.",
            ".git\\config::$DATA",
            ".git\\config.worktree. .",
            ".git\\CONFIG~1.WOR",
            "config::$data",
        ] {
            assert!(git_konfigdatei(windows), "{windows}");
        }
        assert!(
            !git_konfigdatei("configs")
                && !git_konfigdatei("a.config")
                && !git_konfigdatei("::$DATA")
        );
        assert!(lange_option("--ed", "--edit", 4) && lange_option("--edit", "--edit", 4));
        assert!(!lange_option("--e", "--edit", 4) && !lange_option("--edits", "--edit", 4));
        assert!(
            !git_konfigdatei("config/x") && !git_konfigdatei("my-config") && !git_konfigdatei("")
        );
        assert!(nennt_worktree_config("x=Extensions.WorktreeConfig=1"));
        assert!(!nennt_worktree_config("extensions.worktree"));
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

    /// The time the running thread spent on a CPU, in nanoseconds (Linux: first field of `/proc/thread-self/schedstat`); `None`
    /// where the file is missing or has another form.
    fn faden_ns() -> Option<u128> {
        std::fs::read_to_string("/proc/thread-self/schedstat")
            .ok()?
            .split(' ')
            .next()?
            .parse()
            .ok()
    }

    /// The times of `pruefe_befehl(text)` as the limit counts them ([`faden_ns`], else the clock), in ms: the fastest of up to
    /// ten runs, the first one below `grenze` ends the series. Each run must give `soll` and writes its times to stderr under
    /// `name`.
    #[allow(clippy::print_stderr)]
    fn gezaehlt(name: &str, text: &str, soll: Option<Code>, grenze: u128) -> Vec<u128> {
        let mut ms = Vec::new();
        for _ in 0..10 {
            let (start, vorher) = (std::time::Instant::now(), faden_ns());
            assert_eq!(pruefe_befehl(text), soll, "{name}");
            let uhr = start.elapsed().as_millis();
            let dauer = match (vorher, faden_ns()) {
                (Some(a), Some(b)) => b.saturating_sub(a) / 1_000_000,
                _ => uhr,
            };
            eprintln!("{name}: {dauer} ms gezaehlt, {uhr} ms Uhr");
            ms.push(dauer);
            if dauer < grenze {
                break;
            }
        }
        ms
    }

    /// Contract section 14, G4: 8 MiB of command text well inside the limit of 2000 ms of the gate (100 ms in an optimised build).
    /// The limit stays; what counts is the time the stage itself works. Under Linux that is the CPU time of the test thread, so
    /// the load of other processes on the machine does not decide; elsewhere the time of the clock. The fastest of up to ten runs
    /// counts, the first one inside the limit ends the series (alt: the clock, fastest of three runs). Measured on the Linux test
    /// machine in a debug build: without load 865 ms by the clock and 864 ms of CPU; under a build of the workspace with twelve
    /// copies of the test the clock gave 1745 to 5922 ms, the CPU time 1355 to 1894 ms. A stage whose work grows with the text
    /// beyond the limit stays red in every run.
    /// The further texts count the same way. Each run writes both times to stderr (seen with `--nocapture`), so the margin to
    /// the limit stays visible.
    #[test]
    #[allow(clippy::print_stderr)]
    fn grosser_text_in_der_frist() {
        let stueck = "git -c a.b=c log 'x \"y z\"' push; ";
        let text = stueck.repeat(8 * 1024 * 1024 / stueck.len());
        let grenze = if cfg!(debug_assertions) { 2000 } else { 100 };
        let ms = gezaehlt("8 MiB", &text, None, grenze);
        let schnellster = ms.iter().min().copied().unwrap_or(u128::MAX);
        assert!(schnellster < grenze, "{ms:?} ms");
        // Substitutions without an end and many names of rank 1 in one command stay linear too. The small text comes first: a
        // quadratic fault fails there within seconds, with the large text the test would hang.
        for (text, soll) in [
            ("\"$( ".repeat(16 * 1024), None),
            ("\"$( ".repeat(512 * 1024), None),
            ("GIT_DIR ".repeat(1024 * 1024), Some(Code::Unklar)),
            // Many git calls in one command, each followed by many words; also with a comment and a here document, which
            // the stage reads twice, and with backticks, whose text is split on its own.
            ("git commit ".repeat(8 * 1024), Some(Code::Unklar)),
            ("git commit ".repeat(64 * 1024), Some(Code::Unklar)),
            ("a b ".repeat(256 * 1024) + "#'\n<<E", None),
            ("`a` ".repeat(256 * 1024), None),
            ("eval eval ".repeat(64 * 1024), None),
        ] {
            let anfang: String = text.chars().take(12).collect();
            let name = format!("{anfang:?} mit {} Bytes", text.len());
            let ms = gezaehlt(&name, &text, soll, grenze);
            let schnellster = ms.iter().min().copied().unwrap_or(u128::MAX);
            assert!(schnellster < grenze, "{name}: {ms:?} ms");
        }
    }
}

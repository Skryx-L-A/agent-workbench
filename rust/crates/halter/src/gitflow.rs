//! The branch model of the company on the side of the workbench (contract `rust/spec/git-adapter/README.md`, section 7):
//! the ticket key, the names of branches, the commit message with its ticket key and without a co-author trailer, Jira
//! smart commands and path commits.
//!
//! The holder checks branch names before a push (stage G5, [`crate::git`]); the workflow checks every commit of a push
//! with [`schub_pruefen`] before the decision point issues an approval. The gate at the server checks again and stays the
//! border: at most one `release/` branch and the refusal of every non-fast-forward update are built there.

/// Why a commit message is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nachricht {
    /// The message does not start at byte 0 with a ticket key followed by `:`, a space or the end of the first line.
    OhneTicket,
    /// A line starts with `co-authored-by:` (any case).
    CoAutor,
}

/// Why the workflow refuses a push before it asks for an approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Befund {
    /// The branch is not a branch of the model ([`zweig`]).
    Zweig,
    /// A commit message has no ticket key at its start.
    OhneTicket,
    /// A commit message has a co-author line.
    CoAutor,
    /// A commit message holds a Jira smart command and the push has no single approval for it.
    SmartCommand,
    /// A commit changes a file outside the paths of the task (no path commit).
    FremderPfad,
    /// The push holds no commit.
    Leer,
}

/// One commit of a push as the workflow read it from the local repository: its full message and the paths it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The full message (`git log --format=%B`).
    pub nachricht: String,
    /// The changed paths, relative to the root of the repository (`git diff-tree --name-only -r`).
    pub dateien: Vec<String>,
}

/// Length of a ticket key at the start of `t` (`[A-Z][A-Z0-9]{1,9}-[1-9][0-9]{0,6}`), `None` without one. The digits are
/// taken as far as they go, so `ABC-12345678` has no key (eight digits).
#[must_use]
pub fn ticket_am_anfang(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    if !b.first().is_some_and(u8::is_ascii_uppercase) {
        return None;
    }
    let projekt = b
        .iter()
        .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .count();
    if !(2..=10).contains(&projekt) || b.get(projekt) != Some(&b'-') {
        return None;
    }
    let ziffern = b[projekt + 1..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count();
    if !(1..=7).contains(&ziffern) || b[projekt + 1] == b'0' {
        return None;
    }
    Some(projekt + 1 + ziffern)
}

/// `true` if `rest` is a valid name part of a branch: 1 to `max` bytes of `[A-Za-z0-9._-]`, an alphanumeric first byte,
/// no `..`, not on `.lock`.
fn name_ok(rest: &str, max: usize) -> bool {
    (1..=max).contains(&rest.len())
        && rest
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        && rest.as_bytes()[0].is_ascii_alphanumeric()
        && !rest.contains("..")
        && rest.strip_suffix(".lock").is_none()
}

/// `true` for a version `X.Y.Z`: three numbers of 1 to 9 digits without a leading zero, separated by `.`.
#[must_use]
pub fn fassung(t: &str) -> bool {
    let teile: Vec<&str> = t.split('.').collect();
    teile.len() == 3
        && teile.iter().all(|z| {
            (1..=9).contains(&z.len())
                && z.bytes().all(|c| c.is_ascii_digit())
                && (z.len() == 1 || !z.starts_with('0'))
        })
}

/// `true` if `t` is exactly a ticket key.
#[must_use]
pub fn ticket(t: &str) -> bool {
    ticket_am_anfang(t) == Some(t.len())
}

/// `true` if `name` (without `refs/heads/`) is a branch of the model of the company: `master`, `develop`,
/// `feature/<name>`, `hotfix/<X.Y.Z>` or `release/<X.Y.Z>`. `<name>` is 1 to 120 bytes of `[A-Za-z0-9._-]` with an
/// alphanumeric first byte, no `..` and no end `.lock`. With `ticket_im_zweig` (the project demands it, switch of the
/// target) `<name>` starts with a ticket key followed by its end or `-`.
#[must_use]
pub fn zweig(name: &str, ticket_im_zweig: bool) -> bool {
    if matches!(name, "master" | "develop") {
        return true;
    }
    if let Some(v) = name
        .strip_prefix("release/")
        .or_else(|| name.strip_prefix("hotfix/"))
    {
        return fassung(v);
    }
    let Some(rest) = name.strip_prefix("feature/") else {
        return false;
    };
    if !name_ok(rest, 120) {
        return false;
    }
    !ticket_im_zweig
        || ticket_am_anfang(rest)
            .is_some_and(|n| matches!(rest.as_bytes().get(n), None | Some(b'-')))
}

/// Checks a commit message.
///
/// # Errors
/// [`Nachricht::CoAutor`] before [`Nachricht::OhneTicket`]: a co-author line is refused in any case.
pub fn nachricht(text: &str) -> Result<(), Nachricht> {
    let co_autor = text.lines().any(|z| {
        z.trim_start()
            .get(..15)
            .is_some_and(|k| k.eq_ignore_ascii_case("co-authored-by:"))
    });
    if co_autor {
        return Err(Nachricht::CoAutor);
    }
    let n = ticket_am_anfang(text).ok_or(Nachricht::OhneTicket)?;
    match text.as_bytes().get(n) {
        None | Some(b':' | b' ' | b'\n' | b'\r') => Ok(()),
        Some(_) => Err(Nachricht::OhneTicket),
    }
}

/// `true` if `text` holds a Jira smart command: a word that starts with `#` and a letter (`#comment`, `#time`, a
/// transition such as `#resolve`). The ticket key is mandatory in every message, so each such word acts on the ticket;
/// the check takes every one, also in the body.
#[must_use]
pub fn smart_command(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace()).any(|w| {
        w.strip_prefix('#')
            .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic()))
    })
}

/// `true` if `datei` lies in one of `pfade`: equal to an entry, or below an entry that ends with `/`.
fn im_pfad(datei: &str, pfade: &[&str]) -> bool {
    pfade.iter().any(|p| {
        if p.ends_with('/') {
            datei.starts_with(p) && datei.len() > p.len()
        } else {
            datei == *p
        }
    })
}

/// The check of the workflow before the decision point issues an approval for a push of `zweig`: the branch name, then
/// every commit in order (no co-author line, ticket key at the start, a smart command only with `smart_freigegeben`,
/// every changed path in `pfade`).
///
/// # Errors
/// The first [`Befund`].
pub fn schub_pruefen(
    zweig_name: &str,
    ticket_im_zweig: bool,
    commits: &[Commit],
    pfade: &[&str],
    smart_freigegeben: bool,
) -> Result<(), Befund> {
    if !zweig(zweig_name, ticket_im_zweig) {
        return Err(Befund::Zweig);
    }
    if commits.is_empty() {
        return Err(Befund::Leer);
    }
    for c in commits {
        nachricht(&c.nachricht).map_err(|n| match n {
            Nachricht::OhneTicket => Befund::OhneTicket,
            Nachricht::CoAutor => Befund::CoAutor,
        })?;
        if smart_command(&c.nachricht) && !smart_freigegeben {
            return Err(Befund::SmartCommand);
        }
        if c.dateien.is_empty() || !c.dateien.iter().all(|d| im_pfad(d, pfade)) {
            return Err(Befund::FremderPfad);
        }
    }
    Ok(())
}

/// The decision of the gate at the server for one ref of a push: the field `refs` of its answer line (contract
/// `rust/spec/git-adapter/README.md`, section 7). It never holds a value of a secret or a rule of the company.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorRef {
    /// The full ref name.
    pub r#ref: String,
    /// `erlaubt`, `abgelehnt` or `nicht_eingetragen`.
    pub entscheidung: String,
    /// The code of the gate, `None` when the gate gives none.
    pub code: Option<String>,
    /// The ids of the commits the gate checked for this ref.
    pub commits: Vec<String>,
    /// Each finding: its stage (a code of the gate) and the id of its commit, if it names one.
    pub befunde: Vec<(String, Option<String>)>,
}

/// The decisions per ref from the output of `git push`: the last line `remote: {…}` that is a JSON object with an array
/// `refs` (the answer line of the hook of the gate, which git shows with `remote: ` in front). `None` without such a line,
/// for example an answer with an error code of the gate, which carries no `refs`.
#[must_use]
pub fn tor_antwort(ausgabe: &str) -> Option<Vec<TorRef>> {
    ausgabe.lines().rev().find_map(|z| {
        let json = z
            .strip_prefix("remote: ")?
            .trim_end_matches(|c: char| c.is_ascii_whitespace())
            .trim_end_matches("\u{1b}[K");
        let wert: serde_json::Value = serde_json::from_str(json).ok()?;
        wert.get("refs")?.as_array()?.iter().map(tor_ref).collect()
    })
}

fn tor_ref(v: &serde_json::Value) -> Option<TorRef> {
    let text = |k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let commits: Vec<String> = v
        .get("commits")?
        .as_array()?
        .iter()
        .map(|c| c.as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    let befunde = v
        .get("funde")?
        .as_array()?
        .iter()
        .map(|f| {
            let stufe = f.get("stufe")?.as_str()?.to_owned();
            let commit = f
                .get("commit")
                .and_then(serde_json::Value::as_u64)
                .and_then(|i| commits.get(usize::try_from(i).ok()?).cloned());
            Some((stufe, commit))
        })
        .collect::<Option<_>>()?;
    Some(TorRef {
        r#ref: text("ref")?,
        entscheidung: text("entscheidung")?,
        code: text("code"),
        commits,
        befunde,
    })
}

/// The decisions as lines for the agent: per ref `<ref> <entscheidung> <code or ->`, then per finding
/// `  <stufe> <commit or ->`, or without findings `  <commit>` for each checked commit of a refused ref.
#[must_use]
pub fn tor_anzeige(refs: &[TorRef]) -> String {
    use std::fmt::Write as _;
    let mut aus = String::new();
    for r in refs {
        let code = r.code.as_deref().unwrap_or("-");
        let _ = writeln!(aus, "{} {} {code}", r.r#ref, r.entscheidung);
        for (stufe, commit) in &r.befunde {
            let _ = writeln!(aus, "  {stufe} {}", commit.as_deref().unwrap_or("-"));
        }
        if r.befunde.is_empty() && r.entscheidung == "abgelehnt" {
            for c in &r.commits {
                let _ = writeln!(aus, "  {c}");
            }
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::{
        Befund, Commit, Nachricht, TorRef, fassung, nachricht, schub_pruefen, smart_command,
        ticket, ticket_am_anfang, tor_antwort, tor_anzeige, zweig,
    };

    #[test]
    fn ticket_schluessel() {
        for gut in ["ABC-1", "AB-1234567", "A1-9", "ABCDEFGHIJ-10"] {
            assert!(ticket(gut), "{gut}");
        }
        for schlecht in [
            "",
            "A-1",
            "abc-1",
            "ABC-0",
            "ABC-01",
            "ABC-12345678",
            "ABC1",
            "ABC-",
            "1BC-1",
            "ABCDEFGHIJK-1",
            "ABC_1",
            "ABC-1x",
        ] {
            assert!(!ticket(schlecht), "{schlecht}");
        }
        assert_eq!(ticket_am_anfang("ABC-12: x"), Some(6));
        assert_eq!(ticket_am_anfang("x ABC-12"), None);
    }

    #[test]
    fn zweige_nach_gitflow() {
        for gut in [
            "master",
            "develop",
            "feature/anmeldung",
            "feature/ABC-12-anmeldung",
            "feature/Anmeldung_2.b-c",
            "hotfix/1.2.1",
            "release/1.2.0",
            "release/10.0.0",
        ] {
            assert!(zweig(gut, false), "{gut}");
        }
        for schlecht in [
            "main",
            "feature/",
            "feature/-x",
            "feature/.x",
            "feature/a/b",
            "feature/a..b",
            "feature/x.lock",
            "feature/a b",
            "hotfix/fehler",
            "hotfix/XY-7-fehler",
            "hotfix/1.2",
            "release/",
            "release/2026.12",
            "release/1.2.0-rc1",
            "release/01.2.0",
            "release/1.2/3",
            "release/1..2",
            "release/1.2.0.4",
            "bugfix/ABC-1-x",
            "Feature/ABC-1-x",
            "develop/x",
            "",
        ] {
            assert!(!zweig(schlecht, false), "{schlecht}");
        }
        let lang = format!("feature/{}", "a".repeat(120));
        assert!(zweig(&lang, false));
        let zu_lang = format!("feature/{}", "a".repeat(121));
        assert!(!zweig(&zu_lang, false));
        // with the switch of the project: a ticket key at the start of the name
        for gut in [
            "feature/ABC-12-anmeldung",
            "feature/ABC-12",
            "hotfix/1.2.1",
            "release/1.2.0",
            "develop",
        ] {
            assert!(zweig(gut, true), "{gut}");
        }
        for schlecht in ["feature/anmeldung", "feature/ABC-12x", "feature/abc-12-x"] {
            assert!(!zweig(schlecht, true), "{schlecht}");
        }
        assert!(fassung("0.0.0") && fassung("123456789.1.0"));
        assert!(!fassung("1234567890.1.0") && !fassung("1.2.x") && !fassung("1.2."));
    }

    #[test]
    fn nachricht_mit_ticket_ohne_co_autor() {
        for gut in [
            "ABC-12: Anmeldung",
            "ABC-12 Anmeldung",
            "ABC-12",
            "ABC-12\n\nText",
            "XY-1: a\n\nSigned-off-by: x",
        ] {
            assert_eq!(nachricht(gut), Ok(()), "{gut}");
        }
        for (schlecht, code) in [
            ("Anmeldung ABC-12", Nachricht::OhneTicket),
            ("abc-12: x", Nachricht::OhneTicket),
            ("ABC-12x: x", Nachricht::OhneTicket),
            (" ABC-12: x", Nachricht::OhneTicket),
            ("", Nachricht::OhneTicket),
            (
                "ABC-12: x\n\nCo-authored-by: A <a@example.invalid>",
                Nachricht::CoAutor,
            ),
            (
                "ABC-12: x\n\nCO-AUTHORED-BY: A <a@example.invalid>",
                Nachricht::CoAutor,
            ),
            ("ABC-12: x\n  co-authored-by: A", Nachricht::CoAutor),
            ("ABC-12: x\nco-authored-by: A\n\nmehr", Nachricht::CoAutor),
            ("ohne\n\nCo-authored-by: A", Nachricht::CoAutor),
        ] {
            assert_eq!(nachricht(schlecht), Err(code), "{schlecht}");
        }
    }

    #[test]
    fn smart_commands_und_pfad_commits() {
        for mit in [
            "ABC-12 #comment erledigt",
            "ABC-12: x #time 1h",
            "ABC-12: x\n\n#resolve",
            "ABC-12: x\t#close",
        ] {
            assert!(smart_command(mit), "{mit}");
        }
        for ohne in [
            "ABC-12: x",
            "ABC-12: Nummer #12",
            "ABC-12: a#b",
            "ABC-12: #",
        ] {
            assert!(!smart_command(ohne), "{ohne}");
        }
        let c = |n: &str, d: &[&str]| Commit {
            nachricht: n.to_owned(),
            dateien: d.iter().map(|s| (*s).to_owned()).collect(),
        };
        let pfade = ["auftrag/", "README.md"];
        let gut = [
            c("ABC-12: a", &["auftrag/a.txt"]),
            c("ABC-12: b", &["README.md", "auftrag/b/c.txt"]),
        ];
        assert_eq!(
            schub_pruefen("feature/x", false, &gut, &pfade, false),
            Ok(())
        );
        for (commits, befund) in [
            (vec![c("ABC-12: a", &["auftrag.txt"])], Befund::FremderPfad),
            (vec![c("ABC-12: a", &["auftrag/"])], Befund::FremderPfad),
            (
                vec![c("ABC-12: a", &["README.md.bak"])],
                Befund::FremderPfad,
            ),
            (vec![c("ABC-12: a", &[])], Befund::FremderPfad),
            (vec![c("a", &["README.md"])], Befund::OhneTicket),
            (
                vec![
                    c("ABC-12: a", &["README.md"]),
                    c("ABC-12: b\n\nCo-authored-by: A", &["README.md"]),
                ],
                Befund::CoAutor,
            ),
            (
                vec![c("ABC-12 #resolve", &["README.md"])],
                Befund::SmartCommand,
            ),
            (vec![], Befund::Leer),
        ] {
            assert_eq!(
                schub_pruefen("feature/x", false, &commits, &pfade, false),
                Err(befund),
                "{commits:?}"
            );
        }
        let smart = [c("ABC-12 #resolve", &["README.md"])];
        assert_eq!(
            schub_pruefen("feature/x", false, &smart, &pfade, true),
            Ok(())
        );
        assert_eq!(
            schub_pruefen("feature/x", true, &gut, &pfade, false),
            Err(Befund::Zweig)
        );
        assert_eq!(schub_pruefen("master", false, &gut, &pfade, false), Ok(()));
    }

    #[test]
    fn antwort_des_tors_je_ref() {
        let a = "1".repeat(40);
        let b = "2".repeat(40);
        let zeile = format!(
            "{{\"entscheidung\":\"abgelehnt\",\"code\":\"et.trailer\",\"grund\":\"x\",\"funde\":[],\"refs\":[\
             {{\"ref\":\"refs/heads/feature/a\",\"entscheidung\":\"abgelehnt\",\"code\":\"et.trailer\",\
             \"commits\":[\"{a}\",\"{b}\"],\"funde\":[{{\"stufe\":\"et.trailer\",\"aenderung\":null,\"commit\":1,\
             \"datei\":null,\"zeile\":3,\"art\":\"trailer\",\"eintrag\":1}}]}},\
             {{\"ref\":\"refs/heads/feature/b\",\"entscheidung\":\"erlaubt\",\"code\":null,\"commits\":[\"{a}\"],\
             \"funde\":[]}}]}}"
        );
        // git shows the line of the hook with `remote: ` in front and may add a suffix of its own
        let ausgabe = format!(
            "To http://127.0.0.1:1/gruppe/repo.git\nremote: wb-export-tor: et.trailer        \nremote: {zeile}\u{1b}[K\n ! [remote rejected] feature/a -> feature/a (pre-receive hook declined)\n"
        );
        let refs = tor_antwort(&ausgabe).expect("refs");
        assert_eq!(
            refs,
            [
                TorRef {
                    r#ref: "refs/heads/feature/a".to_owned(),
                    entscheidung: "abgelehnt".to_owned(),
                    code: Some("et.trailer".to_owned()),
                    commits: vec![a.clone(), b.clone()],
                    befunde: vec![("et.trailer".to_owned(), Some(b.clone()))],
                },
                TorRef {
                    r#ref: "refs/heads/feature/b".to_owned(),
                    entscheidung: "erlaubt".to_owned(),
                    code: None,
                    commits: vec![a.clone()],
                    befunde: Vec::new(),
                },
            ]
        );
        assert_eq!(
            tor_anzeige(&refs),
            format!(
                "refs/heads/feature/a abgelehnt et.trailer\n  et.trailer {b}\nrefs/heads/feature/b erlaubt -\n"
            )
        );
        let ohne_funde = TorRef {
            befunde: Vec::new(),
            ..refs[0].clone()
        };
        assert_eq!(
            tor_anzeige(&[ohne_funde]),
            format!("refs/heads/feature/a abgelehnt et.trailer\n  {a}\n  {b}\n")
        );
        // an answer with an error code carries no `refs`; other lines are no answer
        for ohne in [
            "remote: {\"entscheidung\":\"abgelehnt\",\"code\":\"et.intern\"}\n",
            "remote: refs kaputt\n",
            "{\"refs\":[]}\n",
            "remote: {\"refs\":[{\"ref\":\"refs/heads/a\"}]}\n",
            "",
        ] {
            assert_eq!(tor_antwort(ohne), None, "{ohne:?}");
        }
        assert_eq!(tor_antwort("remote: {\"refs\":[]}\n"), Some(Vec::new()));
    }
}

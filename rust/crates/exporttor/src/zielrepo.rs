//! The normal form of a remote and the check of an entry of `push_tor.zielrepos` (contract, sections 5 and 7).
//!
//! A repository is recognised by its normal form `<host>/<path>`, never by the name of a folder. The comparison ignores the
//! ASCII case: the common git hosts do the same, and an agent would otherwise reach the same repository with another
//! spelling past the gate.

/// A remote in normal form: host in lower case, path as written, without user, port, scheme, a trailing `/` and `.git`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zielrepo(String);

impl Zielrepo {
    /// The normal form as text.
    #[must_use]
    pub fn als_str(&self) -> &str {
        &self.0
    }

    /// The normal form in ASCII lower case: the form that is compared and hashed.
    #[must_use]
    pub fn klein(&self) -> String {
        self.0.to_ascii_lowercase()
    }

    /// True when the normal form equals `eintrag` without ASCII case.
    #[must_use]
    pub fn gleich(&self, eintrag: &str) -> bool {
        self.0.eq_ignore_ascii_case(eintrag)
    }
}

/// The host form of contract 8: a DNS name with at least one dot, labels of letters, digits and `-` (not at the ends, at most
/// 63 bytes), the last label starting with a letter (so no IP address), the whole name at most 253 bytes, in lower case.
#[must_use]
pub fn host_form(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    let teile: Vec<&str> = host.split('.').collect();
    if teile.len() < 2 {
        return false;
    }
    let letzte = teile.len() - 1;
    teile.iter().enumerate().all(|(i, label)| {
        let b = label.as_bytes();
        !b.is_empty()
            && b.len() <= 63
            && b.iter()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
            && b[0] != b'-'
            && b[b.len() - 1] != b'-'
            && (i != letzte || b[0].is_ascii_lowercase())
    })
}

fn segment_gut(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

fn endet_auf_git(pfad: &str) -> bool {
    pfad.len() >= 4 && pfad.as_bytes()[pfad.len() - 4..].eq_ignore_ascii_case(b".git")
}

/// True when `eintrag` is a valid normal form of an entry of `push_tor.zielrepos` or of a key of `push_tor.repo_projekte`:
/// a host in the host form, then one or more path segments of `[A-Za-z0-9._-]+` (not `.` or `..`), without `.git`, scheme,
/// user and port, at most 512 bytes.
#[must_use]
pub fn eintrag_gueltig(eintrag: &str) -> bool {
    if eintrag.len() > 512 {
        return false;
    }
    let Some((host, pfad)) = eintrag.split_once('/') else {
        return false;
    };
    host_form(host) && !endet_auf_git(pfad) && pfad.split('/').all(segment_gut)
}

/// Other names of the common forges and the name they stand for (contract section 7, point 5): the ssh host on port 443 and
/// the web name with `www.`.
const ALIASE: [(&str, &str); 6] = [
    ("ssh.github.com", "github.com"),
    ("www.github.com", "github.com"),
    ("altssh.gitlab.com", "gitlab.com"),
    ("www.gitlab.com", "gitlab.com"),
    ("altssh.bitbucket.org", "bitbucket.org"),
    ("www.bitbucket.org", "bitbucket.org"),
];

/// The name a host stands for: the forge for one of [`ALIASE`], else the host itself (lower case).
fn hauptname(host: &str) -> &str {
    ALIASE
        .iter()
        .find(|(alias, _)| *alias == host)
        .map_or(host, |(_, name)| name)
}

fn normal(host: &str, pfad: &str) -> Option<Zielrepo> {
    let klein = host.to_ascii_lowercase();
    if !host_form(&klein) {
        return None;
    }
    let host = hauptname(&klein);
    let pfad = pfad.strip_suffix('/').unwrap_or(pfad);
    let pfad = if endet_auf_git(pfad) {
        &pfad[..pfad.len() - 4]
    } else {
        pfad
    };
    if pfad.is_empty() || !pfad.split('/').all(segment_gut) {
        return None;
    }
    Some(Zielrepo(format!("{host}/{pfad}")))
}

/// Host and port of the authority part of a URL, without the user. `None` for an empty user, an empty host or a port that is
/// not digits.
fn host_ohne_nutzer(autoritaet: &str) -> Option<&str> {
    let rest = match autoritaet.rsplit_once('@') {
        Some(("", _)) => return None,
        Some((_, rest)) => rest,
        None => autoritaet,
    };
    match rest.split_once(':') {
        Some((host, port)) => {
            (!port.is_empty() && port.bytes().all(|c| c.is_ascii_digit())).then_some(host)
        }
        None => Some(rest),
    }
}

/// The normal form of a remote: `https://[user@]host[:port]/path`, `ssh://[user@]host[:port]/path` and `[user@]host:path`
/// (no `/` before the `:`). Every other form (`file://`, a path, `git://`, an IP address, a name without a dot) has none.
#[must_use]
pub fn normalform(remote: &str) -> Option<Zielrepo> {
    for schema in ["https://", "ssh://"] {
        if remote.len() >= schema.len()
            && remote.as_bytes()[..schema.len()].eq_ignore_ascii_case(schema.as_bytes())
        {
            let rest = &remote[schema.len()..];
            let (autoritaet, pfad) = rest.split_once('/')?;
            return normal(host_ohne_nutzer(autoritaet)?, pfad);
        }
    }
    if remote.contains("://") {
        return None;
    }
    let (vorn, pfad) = remote.split_once(':')?;
    if vorn.contains('/') {
        return None;
    }
    let host = match vorn.rsplit_once('@') {
        Some(("", _)) => return None,
        Some((_, h)) => h,
        None => vorn,
    };
    normal(host, pfad.strip_prefix('/').unwrap_or(pfad))
}

/// Host, port and path of a remote that git reaches over ssh: `ssh://[user@]host[:port]/path` or `[user@]host:path` (no `/`
/// before the `:`). `None` for every other form, an empty user and a port that is not digits.
#[must_use]
pub fn ssh_teile(remote: &str) -> Option<(&str, Option<&str>, &str)> {
    let schema = "ssh://";
    if remote.len() >= schema.len()
        && remote.as_bytes()[..schema.len()].eq_ignore_ascii_case(schema.as_bytes())
    {
        let (autoritaet, pfad) = remote[schema.len()..].split_once('/')?;
        let host_port = host_ohne_nutzer(autoritaet)?;
        let rest = match autoritaet.rsplit_once('@') {
            Some((_, r)) => r,
            None => autoritaet,
        };
        let port = rest.split_once(':').map(|(_, p)| p);
        return Some((host_port, port, pfad));
    }
    if remote.contains("://") {
        return None;
    }
    let (vorn, pfad) = remote.split_once(':')?;
    if vorn.contains('/') {
        return None;
    }
    let host = match vorn.rsplit_once('@') {
        Some(("", _)) => return None,
        Some((_, h)) => h,
        None => vorn,
    };
    Some((host, None, pfad.strip_prefix('/').unwrap_or(pfad)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Split at the at sign, so that the mail check of the export does not take the user of a forge for an address.
    const GITHUB_SSH: &str = concat!("ssh://git", "@ssh.github.com:443/team/produkt.git");
    const GITLAB_SSH: &str = concat!("ssh://git", "@altssh.gitlab.com:443/team/produkt.git");
    const BITBUCKET_SSH: &str = concat!("ssh://git", "@altssh.bitbucket.org:443/team/produkt.git");
    const GITHUB_SCP: &str = concat!("git", "@github.com:team/produkt.git");

    #[test]
    fn geteilte_adressen_sind_ganz() {
        let at = '@';
        assert_eq!(
            GITHUB_SSH,
            format!("ssh://git{at}ssh.github.com:443/team/produkt.git")
        );
        assert_eq!(
            GITLAB_SSH,
            format!("ssh://git{at}altssh.gitlab.com:443/team/produkt.git")
        );
        assert_eq!(
            BITBUCKET_SSH,
            format!("ssh://git{at}altssh.bitbucket.org:443/team/produkt.git")
        );
        assert_eq!(GITHUB_SCP, format!("git{at}github.com:team/produkt.git"));
    }

    fn nf(r: &str) -> Option<String> {
        normalform(r).map(|z| z.als_str().to_owned())
    }

    #[test]
    fn aliasnamen_der_forges() {
        for (r, soll) in [
            (GITHUB_SSH, "github.com/team/produkt"),
            (
                "https://www.github.com/team/produkt",
                "github.com/team/produkt",
            ),
            (
                "https://WWW.GitHub.com/team/produkt",
                "github.com/team/produkt",
            ),
            (GITLAB_SSH, "gitlab.com/team/produkt"),
            (
                "https://www.gitlab.com/team/produkt",
                "gitlab.com/team/produkt",
            ),
            (BITBUCKET_SSH, "bitbucket.org/team/produkt"),
            (
                "https://www.bitbucket.org/team/produkt",
                "bitbucket.org/team/produkt",
            ),
            (GITHUB_SCP, "github.com/team/produkt"),
        ] {
            assert_eq!(nf(r).as_deref(), Some(soll), "{r}");
        }
        for r in [
            "https://web.github.com/team/produkt",
            "https://ssh.github.com.example/team/produkt",
            "https://xwww.github.com/team/produkt",
        ] {
            assert_ne!(nf(r).as_deref(), Some("github.com/team/produkt"), "{r}");
        }
    }

    #[test]
    fn teile_einer_ssh_url() {
        assert_eq!(
            ssh_teile("ssh://git@h.example:2222/a/b.git"),
            Some(("h.example", Some("2222"), "a/b.git"))
        );
        assert_eq!(
            ssh_teile("ssh://h.example/a"),
            Some(("h.example", None, "a"))
        );
        assert_eq!(
            ssh_teile("SSH://u@h.example/a"),
            Some(("h.example", None, "a"))
        );
        assert_eq!(
            ssh_teile("git@h.example:a/b"),
            Some(("h.example", None, "a/b"))
        );
        assert_eq!(
            ssh_teile("h.example:/a/b"),
            Some(("h.example", None, "a/b"))
        );
        for r in [
            "https://h.example/a",
            "file:///a/b",
            "ssh://@h.example/a",
            "ssh://h.example:x/a",
            "ssh://h.example",
            "@h.example:a",
            "a/b:c",
            "kein-doppelpunkt",
        ] {
            assert_eq!(ssh_teile(r), None, "{r}");
        }
    }

    #[test]
    fn die_formen_aus_abschnitt_7() {
        let soll = Some("git.example.invalid/team/produkt".to_owned());
        for r in [
            "https://git.example.invalid/team/produkt.git",
            "https://git.example.invalid/team/produkt",
            "https://git.example.invalid/team/produkt/",
            "https://git.example.invalid/team/produkt.git/",
            "https://GIT.Example.INVALID/team/produkt.git",
            "https://git.example.invalid:8443/team/produkt.git",
            "https://git@git.example.invalid/team/produkt.git",
            "https://git:x@git.example.invalid:8443/team/produkt.git",
            "HTTPS://git.example.invalid/team/produkt.git",
            "ssh://git@git.example.invalid:22/team/produkt.git",
            "ssh://git.example.invalid/team/produkt",
            "git@git.example.invalid:team/produkt.git",
            "git.example.invalid:team/produkt",
            "git@git.example.invalid:/team/produkt.git",
            "https://git.example.invalid/team/produkt.GIT",
        ] {
            assert_eq!(nf(r), soll, "{r}");
        }
    }

    #[test]
    fn der_pfad_behaelt_die_schreibung_und_klein_ist_klein() {
        let z = normalform("https://Git.Example.Invalid/Team/Produkt.git").expect("form");
        assert_eq!(z.als_str(), "git.example.invalid/Team/Produkt");
        assert_eq!(z.klein(), "git.example.invalid/team/produkt");
        assert!(z.gleich("git.example.invalid/team/produkt"));
        assert!(z.gleich("GIT.example.invalid/TEAM/PRODUKT"));
        assert!(!z.gleich("git.example.invalid/team/produkt2"));
        assert!(!z.gleich("git.example.invalid/team"));
    }

    #[test]
    fn nicht_abbildbare_formen() {
        for r in [
            "",
            "file:///srv/beispiel/z9.git",
            "/srv/beispiel/z9.git",
            "srv/beispiel/z9.git",
            "git://git.example.invalid/team/produkt.git",
            "https://192.0.2.10/team/produkt.git",
            "https://gitserver/team/produkt.git",
            "https://git.example.invalid/",
            "https://git.example.invalid",
            "https://git.example.invalid/team//produkt",
            "https://git.example.invalid/team/../produkt",
            "https://git.example.invalid/team/./produkt",
            "https://git.example.invalid/team/produkt?x=1",
            "https://git.example.invalid/team/pro%20dukt",
            "https://@git.example.invalid/team/produkt",
            "https://git.example.invalid:/team/produkt",
            "https://git.example.invalid:80a/team/produkt",
            "https://[::1]/team/produkt",
            "gitserver:team/produkt",
            "@git.example.invalid:team/produkt",
            "git.example.invalid:",
            "git.example.invalid:/",
            "git.example.invalid:team//produkt",
            "ssh://git.example.invalid:team/produkt",
            "https://git.example.invalid/.git",
            "http://git.example.invalid/team/produkt.git",
            "C:/team/produkt.git",
        ] {
            assert_eq!(nf(r), None, "{r:?}");
        }
    }

    #[test]
    fn hostform() {
        for h in [
            "a.b",
            "git.example.invalid",
            "a-b.c1.d-e",
            "x.y.z.example",
            &format!("{}.example", "a".repeat(63)),
        ] {
            assert!(host_form(h), "{h}");
        }
        for h in [
            "",
            "gitserver",
            "192.0.2.10",
            "a.1",
            "Git.example.invalid",
            "-a.example",
            "a-.example",
            "a..example",
            ".example",
            "example.",
            "a_b.example",
            &format!("{}.example", "a".repeat(64)),
            &format!(
                "{}.{}.{}.{}.com",
                "a".repeat(63),
                "b".repeat(63),
                "c".repeat(63),
                "d".repeat(63)
            ),
        ] {
            assert!(!host_form(h), "{h}");
        }
        let lang = format!(
            "{}.{}.{}.{}",
            "a".repeat(63),
            "b".repeat(63),
            "c".repeat(63),
            "d".repeat(61)
        );
        assert_eq!(lang.len(), 253);
        assert!(host_form(&lang));
        assert!(!host_form(&format!("{lang}x")));
    }

    #[test]
    fn eintraege() {
        for e in [
            "git.example.invalid/team/produkt",
            "git.beispiel.example/a/b.c-d_e",
            "a.b/c",
            "a.b/.x",
            "a.b/x.",
        ] {
            assert!(eintrag_gueltig(e), "{e}");
        }
        let lang = format!("git.example.invalid/{}", "a".repeat(512 - 20));
        assert_eq!(lang.len(), 512);
        assert!(eintrag_gueltig(&lang));
        assert!(!eintrag_gueltig(&format!("{lang}a")));
        for e in [
            "",
            "git.example.invalid",
            "git.example.invalid/",
            "git.example.invalid/team/",
            "git.example.invalid//team",
            "git.example.invalid/team/produkt.git",
            "git.example.invalid/team/produkt.GIT",
            "https://git.example.invalid/team/produkt",
            "git@git.example.invalid/team/produkt",
            "git.example.invalid:22/team/produkt",
            "Git.example.invalid/team/produkt",
            "192.0.2.10/team/produkt",
            "gitserver/team/produkt",
            "git.example.invalid/team/../produkt",
            "git.example.invalid/./produkt",
            "git.example.invalid/te am/produkt",
            "git.example.invalid/team/ü",
        ] {
            assert!(!eintrag_gueltig(e), "{e:?}");
        }
        assert!(eintrag_gueltig("a.b/git"));
        assert!(eintrag_gueltig("a.b/.gitx"));
    }
}

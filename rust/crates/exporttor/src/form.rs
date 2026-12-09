//! Shared checks of form: keys, branch names, hashes, control characters and objects with a closed set of keys. The options,
//! the duty file and the input use the same rules, so the rules stand once.

use serde_json::{Map, Value};

/// A project or customer key: `^[a-z0-9][a-z0-9._-]{0,63}$`.
#[must_use]
pub fn schluessel_gueltig(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// A branch name in the options (contract 5, the form of the catalog): 1 to 255 bytes of `[A-Za-z0-9._/-]` that are also a valid
/// name for git ([`zweig_gueltig`]).
#[must_use]
pub fn zweig_option_gueltig(s: &str) -> bool {
    s.bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'/' | b'-'))
        && zweig_gueltig(s)
}

/// A branch name of the input without `refs/heads/` by the rules of `git check-ref-format` (contract 6.2, Z3), with the extra bounds of the
/// contract: 1 to 255 bytes, not starting with `refs/`. git forbids control characters, blank, `~`, `^`, `:`, `?`, `*`, `[`,
/// `\`, `..`, `@{`, the name `@`, `/` at the start or the end, `//`, `.` at the end, and a segment that starts with `.` or ends
/// in `.lock`. Every other character, UTF-8 included, is allowed.
#[must_use]
pub fn zweig_gueltig(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 255
        && !s.starts_with("refs/")
        && s != "@"
        && !s
            .bytes()
            .any(|c| c <= b' ' || c == 0x7f || b"~^:?*[\\".contains(&c))
        && !s.contains("..")
        && !s.contains("@{")
        && !s.starts_with('/')
        && !s.ends_with(['/', '.'])
        && !s.contains("//")
        && s.split('/')
            .all(|teil| !teil.starts_with('.') && !teil.as_bytes().ends_with(b".lock"))
}

/// A pattern of a branch model: a branch name, or `<prefix>/*` with `*` as the whole last segment; either of them may stand after
/// `refs/` to name refs outside `refs/heads/` (`refs/tags/*`), never after `refs/heads/` (contract 9.2, Z1).
#[must_use]
pub fn zweigmuster_gueltig(s: &str) -> bool {
    match s.strip_prefix("refs/") {
        Some(r) => s.len() <= 255 && !r.starts_with("heads/") && zweigmuster_ohne_refs(r),
        None => zweigmuster_ohne_refs(s),
    }
}

/// A pattern of a branch model without `refs/` at the start.
fn zweigmuster_ohne_refs(s: &str) -> bool {
    match s.strip_suffix("/*") {
        Some(vorn) => s.len() <= 255 && zweig_option_gueltig(vorn),
        None => zweig_option_gueltig(s),
    }
}

/// A commit or approval hash: 40 or 64 lower-case hex digits.
#[must_use]
pub fn hash_gueltig(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64)
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// True for U+0000 to U+001F and U+007F.
#[must_use]
pub fn ist_steuerzeichen(c: char) -> bool {
    c < ' ' || c == '\u{7f}'
}

/// True when the text has no control character (U+0000 to U+001F, U+007F).
#[must_use]
pub fn ohne_steuerzeichen(s: &str) -> bool {
    !s.chars().any(ist_steuerzeichen)
}

/// The object when it has every key of `pflicht`, no key outside `pflicht` and `optional`.
#[must_use]
pub fn objekt<'a>(
    wert: &'a Value,
    pflicht: &[&str],
    optional: &[&str],
) -> Option<&'a Map<String, Value>> {
    let o = wert.as_object()?;
    (pflicht.iter().all(|k| o.contains_key(*k))
        && o.keys()
            .all(|k| pflicht.contains(&k.as_str()) || optional.contains(&k.as_str())))
    .then_some(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn schluessel() {
        for s in ["p1", "p-beispiel", "0a", "a.b_c-d", &"a".repeat(64)] {
            assert!(schluessel_gueltig(s), "{s}");
        }
        for s in [
            "",
            "P1",
            "-a",
            ".a",
            "_a",
            "a b",
            "ä",
            &"a".repeat(65),
            "a/b",
        ] {
            assert!(!schluessel_gueltig(s), "{s:?}");
        }
    }

    #[test]
    fn zweige() {
        for s in [
            "main",
            "feature/x",
            "release-1.2",
            "a/b/c",
            "x_y",
            "a.b",
            &"a".repeat(255),
            "feature/a.b",
            // What git check-ref-format allows (Z3).
            "feature+x",
            "fix#12",
            "f\u{e4}hre",
            "a@b",
            "v1+build",
            "-x",
            "a.lock.b",
        ] {
            assert!(zweig_gueltig(s), "{s}");
        }
        for s in [
            "",
            "/main",
            "main/",
            "a//b",
            "a..b",
            ".hidden",
            "a/.hidden",
            "refs/heads/main",
            "x.lock",
            "a/x.lock",
            "a/x.lock/b",
            "a b",
            "a*b",
            "a~b",
            "a^b",
            "a:b",
            "a?b",
            "a[b",
            "a\\b",
            "a@{b",
            "@",
            "a.",
            "a/b.",
            "a\u{7f}b",
            "a\tb",
            "a\u{1f}b",
            &"a".repeat(256),
        ] {
            assert!(!zweig_gueltig(s), "{s:?}");
        }
        // The options keep the form of the catalog (contract 5): ASCII only.
        for s in ["feature+x", "fix#12", "f\u{e4}hre", "a@b"] {
            assert!(!zweig_option_gueltig(s), "{s}");
        }
        assert!(zweig_option_gueltig("feature/a.b-c_1"));
        assert!(!zweig_option_gueltig("a..b"));
        assert!(zweig_gueltig("refs"));
        assert!(zweig_gueltig("refsx/y"));
        assert!(zweig_gueltig("a.lockx"));
    }

    #[test]
    fn zweigmuster() {
        for s in ["develop", "feature/*", "a/b/*", "release-1/*", "x.y/*"] {
            assert!(zweigmuster_gueltig(s), "{s}");
        }
        for s in [
            "*",
            "/*",
            "feature/*/x",
            "feat*/x",
            "feature*",
            "a/**",
            "a.b./*",
            "refs/heads/x/*",
            ".a/*",
            "a//*",
            "",
        ] {
            assert!(!zweigmuster_gueltig(s), "{s:?}");
        }
        let lang = format!("{}/*", "a".repeat(252));
        assert_eq!(lang.len(), 254);
        assert!(zweigmuster_gueltig(&lang));
        assert!(zweigmuster_gueltig(&format!("{}/*", "a".repeat(253))));
        assert!(!zweigmuster_gueltig(&format!("{}/*", "a".repeat(254))));
        // Refs outside refs/heads/ (Z1).
        for s in [
            "refs/tags/*",
            "refs/tags/v1",
            "refs/for/main",
            "refs/notes/*",
        ] {
            assert!(zweigmuster_gueltig(s), "{s}");
        }
        for s in [
            "refs/heads/*",
            "refs/heads/main",
            "refs/*",
            "refs/",
            "refs/refs/x",
            "refs//a/*",
        ] {
            assert!(!zweigmuster_gueltig(s), "{s}");
        }
        assert!(zweigmuster_gueltig(&format!("refs/{}/*", "a".repeat(248))));
        assert!(!zweigmuster_gueltig(&format!("refs/{}/*", "a".repeat(249))));
    }

    #[test]
    fn hashes() {
        assert!(hash_gueltig(&"1".repeat(40)));
        assert!(hash_gueltig(&"a".repeat(64)));
        for s in [
            String::new(),
            "1".repeat(39),
            "1".repeat(41),
            "1".repeat(63),
            "1".repeat(65),
            "G".repeat(40),
            "A".repeat(40),
        ] {
            assert!(!hash_gueltig(&s), "{s}");
        }
        assert!(hash_gueltig(&format!("{}f9", "0".repeat(38))));
        assert!(!hash_gueltig(&format!("{}g", "0".repeat(39))));
    }

    #[test]
    fn steuerzeichen() {
        assert!(ohne_steuerzeichen("Mira Muster äöü"));
        assert!(ohne_steuerzeichen(""));
        for c in ['\u{0}', '\t', '\n', '\u{1f}', '\u{7f}'] {
            assert!(!ohne_steuerzeichen(&format!("a{c}b")), "{c:?}");
            assert!(ist_steuerzeichen(c));
        }
        assert!(!ist_steuerzeichen(' '));
        assert!(!ist_steuerzeichen('~'));
        assert!(!ist_steuerzeichen('\u{80}'));
    }

    #[test]
    fn geschlossene_objekte() {
        let o = json!({"a": 1, "b": 2});
        assert!(objekt(&o, &["a", "b"], &[]).is_some());
        assert!(objekt(&o, &["a"], &["b"]).is_some());
        assert!(objekt(&o, &["a", "b", "c"], &[]).is_none());
        assert!(objekt(&o, &["a"], &[]).is_none());
        assert!(objekt(&o, &["b"], &["c"]).is_none());
        assert!(objekt(&json!([1]), &[], &[]).is_none());
        assert!(objekt(&json!({}), &[], &["x"]).is_some());
    }
}

//! The path rule of section 5.3: purely lexical, no file system, the same on every platform.
//!
//! The rule hangs on the spelling of a path, never on the system the program runs on: a POSIX form and a Windows form
//! are both read everywhere, so the same input gives the same bytes under Linux and Windows (case G-23).

/// The form of an absolute path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Starts with `/`, but not with `//`.
    Posix,
    /// `^[A-Za-z]:[\\/]`.
    Windows,
}

/// The form of `pfad` when it is absolute (POSIX or Windows), otherwise `None`.
#[must_use]
pub fn absolut(pfad: &str) -> Option<Form> {
    let b = pfad.as_bytes();
    if b.starts_with(b"/") && !b.starts_with(b"//") {
        Some(Form::Posix)
    } else if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && trenner(b[2]) {
        Some(Form::Windows)
    } else {
        None
    }
}

fn trenner(b: u8) -> bool {
    b == b'\\' || b == b'/'
}

/// Whether `cwd` is a working folder of an event: absolute in one of the two forms and without NUL (section 5.3, point 3).
#[must_use]
pub fn cwd_gueltig(cwd: &str) -> bool {
    !cwd.contains('\0') && absolut(cwd).is_some()
}

/// Whether `pfad` lies below `cwd` or is `cwd` itself (section 5.3, points 1 to 6). Every path the rule cannot place lies
/// outside: UNC and device paths, `~`, a drive without a separator, NUL, a path that starts with a single `\` (on Windows
/// relative to the root of the drive), a path of the other form than `cwd`, and under Windows a part that ends with `.` or
/// a space.
#[must_use]
pub fn innen(cwd: &str, pfad: &str) -> bool {
    let pfad = pfad.strip_prefix('@').unwrap_or(pfad);
    let Some(form) = absolut(cwd) else {
        return false;
    };
    let b = pfad.as_bytes();
    if pfad.contains('\0') || b.starts_with(b"\\") || b.starts_with(b"//") || b.starts_with(b"~") {
        return false;
    }
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && absolut(pfad).is_none() {
        return false;
    }
    let voll = match absolut(pfad) {
        Some(f) if f == form => pfad.to_owned(),
        Some(_) => return false,
        None => format!("{cwd}/{pfad}"),
    };
    let (Some(oben), Some(unten)) = (teile(cwd, form), teile(&voll, form)) else {
        return false;
    };
    unten.len() >= oben.len()
        && oben.iter().zip(&unten).all(|(a, b)| match form {
            Form::Posix => a == b,
            Form::Windows => a.eq_ignore_ascii_case(b),
        })
}

/// The parts of an absolute path after the normalisation of point 5; `None` when a Windows part ends with `.` or a space.
/// A Windows path keeps its drive (upper case) as the first part.
fn teile(pfad: &str, form: Form) -> Option<Vec<String>> {
    let mut aus = Vec::new();
    let rest = match form {
        Form::Posix => pfad,
        Form::Windows => {
            aus.push(pfad[..2].to_ascii_uppercase());
            &pfad[2..]
        }
    };
    let roh: Vec<&str> = match form {
        Form::Posix => rest.split('/').collect(),
        Form::Windows => rest.split(['\\', '/']).collect(),
    };
    let wurzel = aus.len();
    for t in roh {
        match t {
            "" | "." => {}
            ".." => {
                if aus.len() > wurzel {
                    aus.pop();
                }
            }
            _ if form == Form::Windows && (t.ends_with('.') || t.ends_with(' ')) => return None,
            _ => aus.push(t.to_owned()),
        }
    }
    Some(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formen() {
        assert_eq!(absolut("/"), Some(Form::Posix));
        assert_eq!(absolut("/a"), Some(Form::Posix));
        assert_eq!(absolut("//a"), None);
        assert_eq!(absolut("C:\\"), Some(Form::Windows));
        assert_eq!(absolut("z:/a"), Some(Form::Windows));
        assert_eq!(absolut("C:"), None);
        assert_eq!(absolut("C:x"), None);
        assert_eq!(absolut("1:\\x"), None);
        assert_eq!(absolut("CC\\x"), None);
        assert_eq!(absolut("a"), None);
        assert_eq!(absolut(""), None);
        assert_eq!(absolut("\\x"), None);
    }

    #[test]
    fn cwd() {
        assert!(cwd_gueltig("/home/x"));
        assert!(cwd_gueltig("C:\\x"));
        assert!(!cwd_gueltig("/home/\0x"));
        assert!(!cwd_gueltig("x"));
        assert!(!cwd_gueltig("//srv/x"));
    }

    #[test]
    fn posix() {
        let c = "/home/b/p";
        for p in [
            "/home/b/p",
            "/home/b/p/",
            "/home/b/p/a",
            "a",
            "./a",
            "a/../b",
            "@a",
            "@/home/b/p/a",
            "@@a",
            "/../home/b/p/a",
            "/home/b/p/a/..",
            "a\\..\\..\\x",
            "/home//b/./p/a",
        ] {
            assert!(innen(c, p), "{p}");
        }
        for p in [
            "/home/b",
            "/home/b/p2",
            "/home/b/P/a",
            "..",
            "../p/../x",
            "a/../../x",
            "~/a",
            "~",
            "@~",
            "//home/b/p/a",
            "\\a",
            "\\\\srv\\a",
            "C:\\home\\b\\p\\a",
            "C:a",
            "C:",
            "/home/b/p/\0",
            "a\0",
            "/",
        ] {
            assert!(!innen(c, p), "{p}");
        }
        assert!(innen("/", "/x"));
        assert!(innen("/", "x"));
        assert!(!innen("x", "x"));
        assert!(!innen("//x", "//x/a"));
    }

    #[test]
    fn windows() {
        let c = "C:\\b\\p";
        for p in [
            "C:\\b\\p",
            "c:\\B\\P\\a",
            "C:/b/p/a",
            "a",
            "a\\..\\b",
            "a/b",
            "@C:\\b\\p\\a",
            "C:\\..\\b\\p\\a",
            "C:\\b\\p\\.\\a",
            "C:\\b\\p\\a.b",
        ] {
            assert!(innen(c, p), "{p}");
        }
        for p in [
            "C:\\b",
            "D:\\b\\p\\a",
            "C:\\b\\p2\\a",
            "C:\\b\\p.\\a",
            "C:\\b\\p \\a",
            "a.",
            "a ",
            "a.\\..\\b",
            "..\\x",
            "C:x",
            "\\b\\p\\a",
            "\\\\?\\C:\\b\\p\\a",
            "/b/p/a",
            "~\\a",
            "C:\\b\\p\\\u{e4}.",
        ] {
            assert!(!innen(c, p), "{p}");
        }
        assert!(!innen("C:\\b.\\p", "C:\\b.\\p\\a"));
        assert!(innen("C:\\", "x"));
        assert!(!innen("C:\\", "D:x"));
    }

    /// A Windows path under a Posix `cwd` lies outside, even when its parts would match (point 4).
    #[test]
    fn andere_form() {
        assert!(innen("/C:", "/C:/x"));
        assert!(!innen("/C:", "C:/x"));
        assert!(!innen("/C:", "C:\\x"));
    }

    #[test]
    fn nicht_ascii_ohne_gross_und_klein() {
        assert!(innen("C:\\\u{c4}", "C:\\\u{c4}\\a"));
        assert!(!innen("C:\\\u{c4}", "C:\\\u{e4}\\a"));
        assert!(!innen("/\u{c4}", "/\u{e4}/a"));
    }
}

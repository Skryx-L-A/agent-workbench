//! The rules of the pilot (section 5.4): the fixed default and the rules file of version 1, which can only make it stricter.

use crate::json;

/// The fixed deny list. No file and no level lifts it.
pub const FESTE_SPERRLISTE: [&str; 4] = ["rm -rf /", "rm -fr /", "sudo", "su"];

/// The largest rules file in bytes (1 MiB); one byte more is `gate.regeln`.
pub const DATEI_GRENZE: usize = 1 << 20;

/// The own search server of the run. The fixed default lets its tools through for pi and opencode; copilot waits for a
/// measured name (section 5.4). A rules file may list it as well.
pub const EIGENER_SERVER: &str = "such-mcp";

/// The MCP hub of the session (contract `mcp-hub`, the one entry `werkbank` of every MCP file). The fixed default lets its
/// tools through for pi and opencode like those of [`EIGENER_SERVER`]; every call still goes through the hub, the decision
/// point and the key holder. copilot waits for a measured name (section 5.4).
pub const HUB_SERVER: &str = "werkbank";

const EINTRAEGE: usize = 256;
const EINTRAG_BYTES: usize = 256;
const SERVER: usize = 64;

/// The effective rules: the fixed deny list joined with the list of the file, and the MCP servers of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Regeln {
    sperrliste: Vec<Vec<String>>,
    mcp: Vec<String>,
}

impl Regeln {
    /// The fixed default alone: the fixed deny list, `mcp` empty.
    #[must_use]
    pub fn vorgabe() -> Regeln {
        Regeln {
            sperrliste: FESTE_SPERRLISTE.iter().map(|e| woerter(e)).collect(),
            mcp: Vec::new(),
        }
    }

    /// Reads a rules file of version 1 and joins it with the fixed default. `None` is `gate.regeln`: more than
    /// [`DATEI_GRENZE`] bytes, no strict JSON, a missing or additional field, a wrong type or a value outside its form.
    #[must_use]
    pub fn aus_datei(text: &[u8]) -> Option<Regeln> {
        if text.len() > DATEI_GRENZE {
            return None;
        }
        let wert = json::lesen(text).ok()?;
        let objekt = wert.as_object()?;
        if objekt.len() != 3 || objekt.get("fassung")?.as_u64()? != 1 {
            return None;
        }
        let liste = objekt.get("sperrliste")?.as_array()?;
        let server = objekt.get("mcp")?.as_array()?;
        if liste.len() > EINTRAEGE || server.len() > SERVER {
            return None;
        }
        let mut regeln = Regeln::vorgabe();
        for e in liste {
            let e = e.as_str().filter(|e| eintrag_gueltig(e))?;
            regeln.sperrliste.push(woerter(e));
        }
        for s in server {
            let s = s.as_str().filter(|s| server_gueltig(s))?;
            if regeln.mcp.iter().any(|x| x == s) {
                return None;
            }
            regeln.mcp.push(s.to_owned());
        }
        Some(regeln)
    }

    /// Whether `befehl` starts with an entry of the deny list, compared in whole words.
    #[must_use]
    pub fn gesperrt(&self, befehl: &str) -> bool {
        let befehl = woerter(befehl);
        self.sperrliste.iter().any(|e| befehl.starts_with(e))
    }

    /// Whether `name` is a tool of a listed server: `<server><trenner><werkzeug>` (section 5.2).
    #[must_use]
    pub fn mcp_erlaubt(&self, name: &str, trenner: char) -> bool {
        self.mcp.iter().any(|s| {
            name.strip_prefix(s.as_str())
                .and_then(|r| r.strip_prefix(trenner))
                .is_some_and(werkzeug_gueltig)
        })
    }
}

/// Whether `name` is `<praefix><werkzeug>` with a valid tool name, byte for byte (section 5.2).
#[must_use]
pub fn werkzeug_mit_praefix(name: &str, praefix: &str) -> bool {
    name.strip_prefix(praefix).is_some_and(werkzeug_gueltig)
}

/// The words of a command or an entry: split at space, tab, `\n` and `\r`; empty words fall away.
fn woerter(text: &str) -> Vec<String> {
    text.split([' ', '\t', '\n', '\r'])
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// ASCII without control characters except tab, at most 256 bytes, at least one word.
fn eintrag_gueltig(e: &str) -> bool {
    e.len() <= EINTRAG_BYTES
        && e.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b))
        && !woerter(e).is_empty()
}

/// `^[a-z0-9][a-z0-9._-]{0,63}$`.
fn server_gueltig(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= SERVER
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c))
}

/// `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`.
fn werkzeug_gueltig(w: &str) -> bool {
    let b = w.as_bytes();
    !b.is_empty()
        && b.len() <= 128
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn datei(sperrliste: &str, mcp: &str) -> Option<Regeln> {
        Regeln::aus_datei(
            format!(r#"{{"fassung":1,"sperrliste":{sperrliste},"mcp":{mcp}}}"#).as_bytes(),
        )
    }

    #[test]
    fn vorgabe_sperrt_ganze_woerter() {
        let r = Regeln::vorgabe();
        for b in [
            "rm -rf /",
            "rm  -rf\t/ x",
            "\n sudo ls",
            "su",
            "su -",
            "rm -fr /",
            "sudo\rx",
        ] {
            assert!(r.gesperrt(b), "{b:?}");
        }
        for b in [
            "",
            "  ",
            "rm -rf /x",
            "rm -rf",
            "sudoedit x",
            "xsudo",
            "ls; sudo x",
            "rm -r -f /",
            "sudo\u{b}x",
            "Sudo",
        ] {
            assert!(!r.gesperrt(b), "{b:?}");
        }
        assert!(!r.mcp_erlaubt("a-b", '-'));
        assert!(!r.mcp_erlaubt("such-mcp-a", '-'));
    }

    #[test]
    fn werkzeug_hinter_praefix() {
        assert!(werkzeug_mit_praefix("p__a", "p__"));
        assert!(werkzeug_mit_praefix("p__a.b-c_9", "p__"));
        for n in [
            "p__", "p___a", "p__.a", "p__a b", "P__a", "p_a", "q__a", "a",
        ] {
            assert!(!werkzeug_mit_praefix(n, "p__"), "{n}");
        }
        assert!(werkzeug_mit_praefix(
            &format!("p__{}", "a".repeat(128)),
            "p__"
        ));
        assert!(!werkzeug_mit_praefix(
            &format!("p__{}", "a".repeat(129)),
            "p__"
        ));
        assert!(datei("[]", &format!("[\"{EIGENER_SERVER}\"]")).is_some());
    }

    #[test]
    fn datei_verschaerft_nur() {
        let r = datei(r#"["git push","  a\tb  "]"#, r#"["tickets","x.y_z-1"]"#).expect("valid");
        assert!(r.gesperrt("git push origin"));
        assert!(r.gesperrt("a b"));
        assert!(r.gesperrt("sudo x"));
        assert!(!r.gesperrt("git status"));
        assert!(!r.gesperrt("a"));
        assert!(r.mcp_erlaubt("tickets-get", '-'));
        assert!(r.mcp_erlaubt("tickets_get", '_'));
        assert!(r.mcp_erlaubt("x.y_z-1-a", '-'));
        assert!(!r.mcp_erlaubt("tickets_get", '-'));
        assert!(!r.mcp_erlaubt("tickets-", '-'));
        assert!(!r.mcp_erlaubt("tickets", '-'));
        assert!(!r.mcp_erlaubt("ticket-get", '-'));
        assert!(!r.mcp_erlaubt("notizen-get", '-'));
        assert!(!r.mcp_erlaubt("tickets--get", '-'));
        assert!(!r.mcp_erlaubt("tickets-get/x", '-'));
        assert!(r.mcp_erlaubt("tickets-G.e_t-1", '-'));
        assert_eq!(datei("[]", "[]"), Some(Regeln::vorgabe()));
    }

    #[test]
    fn werkzeugname_bis_128() {
        let r = datei("[]", r#"["s"]"#).expect("valid");
        assert!(r.mcp_erlaubt(&format!("s-{}", "a".repeat(128)), '-'));
        assert!(!r.mcp_erlaubt(&format!("s-{}", "a".repeat(129)), '-'));
        assert!(r.mcp_erlaubt("s-9", '-'));
        assert!(!r.mcp_erlaubt("s-.a", '-'));
        assert!(!r.mcp_erlaubt("s-_a", '-'));
        assert!(!r.mcp_erlaubt("s-a b", '-'));
    }

    #[test]
    fn form_der_datei() {
        for text in [
            r#"{"fassung":1,"sperrliste":[]}"#,
            r#"{"fassung":1,"mcp":[]}"#,
            r#"{"sperrliste":[],"mcp":[]}"#,
            r#"{"fassung":1,"sperrliste":[],"mcp":[],"aus":true}"#,
            r#"{"fassung":2,"sperrliste":[],"mcp":[]}"#,
            r#"{"fassung":1.0,"sperrliste":[],"mcp":[]}"#,
            r#"{"fassung":"1","sperrliste":[],"mcp":[]}"#,
            r#"{"fassung":1,"sperrliste":{},"mcp":[]}"#,
            r#"{"fassung":1,"sperrliste":[],"mcp":{}}"#,
            r#"{"fassung":1,"sperrliste":[1],"mcp":[]}"#,
            r#"{"fassung":1,"sperrliste":[],"mcp":[1]}"#,
            r#"{"fassung":1,"sperrliste":[],"mcp":[],"fassung":1}"#,
            "[]",
            "",
            "{",
            "\u{feff}{\"fassung\":1,\"sperrliste\":[],\"mcp\":[]}",
        ] {
            assert_eq!(Regeln::aus_datei(text.as_bytes()), None, "{text}");
        }
    }

    #[test]
    fn eintraege() {
        assert!(datei(r#"["a\tb"]"#, "[]").is_some());
        assert!(datei(&format!("[\"{}\"]", "a".repeat(256)), "[]").is_some());
        assert!(datei(&format!("[\"{}\"]", "a".repeat(257)), "[]").is_none());
        for e in [
            r#""""#,
            r#"" ""#,
            r#""\t""#,
            r#""a\nb""#,
            r#""a\rb""#,
            r#""a\u007fb""#,
            r#""a\u001fb""#,
            "\"\u{e4}\"",
        ] {
            assert!(datei(&format!("[{e}]"), "[]").is_none(), "{e}");
        }
        assert!(datei(r#"["~ !"]"#, "[]").is_some());
        let viele = |n: usize| format!("[{}]", vec!["\"a\""; n].join(","));
        assert!(datei(&viele(256), "[]").is_some());
        assert!(datei(&viele(257), "[]").is_none());
    }

    #[test]
    fn server() {
        for s in ["a", "0", "a.b", "a_b", "a-b", "9z"] {
            assert!(datei("[]", &format!("[\"{s}\"]")).is_some(), "{s}");
        }
        assert!(datei("[]", &format!("[\"{}\"]", "a".repeat(64))).is_some());
        assert!(datei("[]", &format!("[\"{}\"]", "a".repeat(65))).is_none());
        for s in ["", "A", "aB", ".a", "-a", "_a", "a b", "a/b", "\u{e4}"] {
            assert!(datei("[]", &format!("[\"{s}\"]")).is_none(), "{s}");
        }
        assert!(datei("[]", r#"["a","a"]"#).is_none());
        let viele = |n: usize| {
            format!(
                "[{}]",
                (0..n)
                    .map(|i| format!("\"s{i}\""))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        };
        assert!(datei("[]", &viele(64)).is_some());
        assert!(datei("[]", &viele(65)).is_none());
    }

    #[test]
    fn grenze_der_datei() {
        let kern = r#"{"fassung":1,"sperrliste":[],"mcp":[]}"#;
        let genau = format!("{kern}{}", " ".repeat(DATEI_GRENZE - kern.len()));
        assert_eq!(genau.len(), DATEI_GRENZE);
        assert!(Regeln::aus_datei(genau.as_bytes()).is_some());
        let mehr = format!("{genau} ");
        assert!(Regeln::aus_datei(mehr.as_bytes()).is_none());
    }
}

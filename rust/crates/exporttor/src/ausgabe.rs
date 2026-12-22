//! What the program writes (contract section 6.3): one line of JSON on stdout with fixed key order and no blanks, and on stderr
//! the line `wb-export-tor: <code>` for every refusal and every error. The texts of the reasons are fixed ASCII; a finding names
//! the place, never what stood there.

use crate::code::Code;
use crate::entscheid::{Ausgeschlossen, Entscheid, Ergebnis};
use crate::fund::Fund;

/// The answer of the program: exit code, stdout and stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ausgang {
    /// The exit code.
    pub rc: u8,
    /// The text for stdout.
    pub stdout: String,
    /// The text for stderr.
    pub stderr: String,
}

pub(crate) fn text(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "null".to_owned())
}

fn zahl_oder_null(z: Option<usize>) -> String {
    z.map_or_else(|| "null".to_owned(), |z| z.to_string())
}

fn text_oder_null(t: Option<&str>) -> String {
    t.map_or_else(|| "null".to_owned(), text)
}

pub(crate) fn fund(f: &Fund) -> String {
    format!(
        "{{\"stufe\":{},\"aenderung\":{},\"commit\":{},\"datei\":{},\"zeile\":{},\"art\":{},\"eintrag\":{}}}",
        text(f.stufe.text()),
        zahl_oder_null(f.aenderung),
        zahl_oder_null(f.commit),
        text_oder_null(f.datei.as_deref()),
        zahl_oder_null(f.zeile),
        text(f.art.text()),
        zahl_oder_null(f.eintrag),
    )
}

fn ausgeschlossen(a: &Ausgeschlossen) -> String {
    format!(
        "{{\"aenderung\":{},\"datei\":{},\"art\":{}}}",
        a.aenderung,
        text_oder_null(a.datei.as_deref()),
        text(a.art.text())
    )
}

impl Ausgang {
    /// An invalid call: nothing on stdout, the code on stderr.
    #[must_use]
    pub fn aufruf() -> Self {
        Self {
            rc: Code::Aufruf.rc(),
            stdout: String::new(),
            stderr: format!("wb-export-tor: {}\n", Code::Aufruf.text()),
        }
    }

    /// `--version`.
    #[must_use]
    pub fn version() -> Self {
        Self {
            rc: 0,
            stdout: format!("wb-export-tor {}\n", env!("CARGO_PKG_VERSION")),
            stderr: String::new(),
        }
    }

    /// A refusal or an error without findings, with the line on stdout (section 6.3).
    #[must_use]
    pub fn fehler(code: Code) -> Self {
        Self {
            rc: code.rc(),
            stdout: format!(
                "{{\"entscheidung\":\"abgelehnt\",\"code\":{},\"grund\":{},\"funde\":[],\"weitere\":0,\"ausgeschlossen\":null,\"uebernommen\":null,\"freigabe\":null}}\n",
                text(code.text()),
                text(code.grund())
            ),
            stderr: format!("wb-export-tor: {}\n", code.text()),
        }
    }

    /// The decision over an input.
    #[must_use]
    pub fn entschieden(e: &Entscheid) -> Self {
        let (code, grund, rc) = match e.code {
            Some(c) => (text(c.text()), text(c.grund()), c.rc()),
            None => ("null".to_owned(), "null".to_owned(), 0),
        };
        let funde: Vec<String> = e.funde.iter().map(fund).collect();
        let aus = e.ausgeschlossen.as_ref().map_or_else(
            || "null".to_owned(),
            |l| {
                format!(
                    "[{}]",
                    l.iter().map(ausgeschlossen).collect::<Vec<_>>().join(",")
                )
            },
        );
        let stdout = format!(
            "{{\"entscheidung\":{},\"code\":{code},\"grund\":{grund},\"funde\":[{}],\"weitere\":{},\"ausgeschlossen\":{aus},\"uebernommen\":{},\"freigabe\":{}}}\n",
            text(e.ergebnis.text()),
            funde.join(","),
            e.weitere,
            zahl_oder_null(e.uebernommen),
            text_oder_null(e.freigabe.as_deref()),
        );
        let stderr = match (e.ergebnis, e.code) {
            (Ergebnis::Abgelehnt, Some(c)) => format!("wb-export-tor: {}\n", c.text()),
            _ => String::new(),
        };
        Self { rc, stdout, stderr }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fund::Art;

    fn leer(ergebnis: Ergebnis, code: Option<Code>) -> Entscheid {
        Entscheid {
            ergebnis,
            code,
            funde: Vec::new(),
            anzahl: 0,
            weitere: 0,
            ausgeschlossen: None,
            uebernommen: None,
            freigabe: None,
        }
    }

    #[test]
    fn aufruf_version_und_fehler() {
        let a = Ausgang::aufruf();
        assert_eq!(
            (a.rc, a.stdout.as_str(), a.stderr.as_str()),
            (64, "", "wb-export-tor: et.aufruf\n")
        );
        let v = Ausgang::version();
        assert_eq!((v.rc, v.stderr.as_str()), (0, ""));
        assert_eq!(
            v.stdout,
            format!("wb-export-tor {}\n", env!("CARGO_PKG_VERSION"))
        );
        let f = Ausgang::fehler(Code::Eingabe);
        assert_eq!(f.rc, 65);
        assert_eq!(
            f.stdout,
            "{\"entscheidung\":\"abgelehnt\",\"code\":\"et.eingabe\",\"grund\":\"Eingabe ungueltig\",\"funde\":[],\"weitere\":0,\"ausgeschlossen\":null,\"uebernommen\":null,\"freigabe\":null}\n"
        );
        assert_eq!(f.stderr, "wb-export-tor: et.eingabe\n");
        assert_eq!(Ausgang::fehler(Code::Intern).rc, 70);
        assert_eq!(Ausgang::fehler(Code::VorgabeUngueltig).rc, 66);
    }

    #[test]
    fn die_zeile_des_vertrags() {
        let e = Entscheid {
            ergebnis: Ergebnis::Abgelehnt,
            code: Some(Code::Sperrliste),
            funde: vec![Fund::in_aenderung(
                Code::Sperrliste,
                0,
                "doku/a.md",
                Some(2),
                Art::Name,
                Some(1),
            )],
            anzahl: 1,
            weitere: 0,
            ausgeschlossen: None,
            uebernommen: None,
            freigabe: None,
        };
        let a = Ausgang::entschieden(&e);
        assert_eq!(a.rc, 1);
        assert_eq!(
            a.stdout,
            "{\"entscheidung\":\"abgelehnt\",\"code\":\"et.sperrliste\",\"grund\":\"Eintrag der Sperrliste gefunden\",\"funde\":[{\"stufe\":\"et.sperrliste\",\"aenderung\":0,\"commit\":null,\"datei\":\"doku/a.md\",\"zeile\":2,\"art\":\"name\",\"eintrag\":1}],\"weitere\":0,\"ausgeschlossen\":null,\"uebernommen\":null,\"freigabe\":null}\n"
        );
        assert_eq!(a.stderr, "wb-export-tor: et.sperrliste\n");
    }

    #[test]
    fn erlaubt_nicht_eingetragen_und_export() {
        let a = Ausgang::entschieden(&leer(Ergebnis::Erlaubt, None));
        assert_eq!((a.rc, a.stderr.as_str()), (0, ""));
        assert_eq!(
            a.stdout,
            "{\"entscheidung\":\"erlaubt\",\"code\":null,\"grund\":null,\"funde\":[],\"weitere\":0,\"ausgeschlossen\":null,\"uebernommen\":null,\"freigabe\":null}\n"
        );
        let mut n = leer(Ergebnis::NichtEingetragen, None);
        n.freigabe = Some("fg-1".to_owned());
        let a = Ausgang::entschieden(&n);
        assert_eq!((a.rc, a.stderr.as_str()), (0, ""));
        assert!(
            a.stdout
                .starts_with("{\"entscheidung\":\"nicht_eingetragen\",\"code\":null")
        );
        assert!(a.stdout.ends_with("\"freigabe\":\"fg-1\"}\n"));
        let mut x = leer(Ergebnis::Erlaubt, None);
        x.uebernommen = Some(2);
        x.ausgeschlossen = Some(vec![Ausgeschlossen {
            aenderung: 1,
            datei: Some("AGENTS.md".to_owned()),
            art: Art::Agents,
        }]);
        let a = Ausgang::entschieden(&x);
        assert!(a.stdout.contains("\"ausgeschlossen\":[{\"aenderung\":1,\"datei\":\"AGENTS.md\",\"art\":\"agents\"}],\"uebernommen\":2,"));
        // A path that holds an entry of the block list stands as null (contract 6.3).
        x.ausgeschlossen = Some(vec![Ausgeschlossen {
            aenderung: 0,
            datei: None,
            art: Art::Rollen,
        }]);
        assert!(
            Ausgang::entschieden(&x).stdout.contains(
                "\"ausgeschlossen\":[{\"aenderung\":0,\"datei\":null,\"art\":\"rollen\"}],"
            )
        );
        x.ausgeschlossen = Some(Vec::new());
        assert!(
            Ausgang::entschieden(&x)
                .stdout
                .contains("\"ausgeschlossen\":[],\"uebernommen\":2,")
        );
    }

    #[test]
    fn weitere_mehrere_funde_und_schreibweise() {
        let mut e = leer(Ergebnis::Abgelehnt, Some(Code::Geheimnis));
        e.funde = vec![
            Fund::in_aenderung(Code::Geheimnis, 3, "a\"b\\c\n.rs", None, Art::PemKopf, None),
            Fund::in_commit(Code::Trailer, 2, Some(5), Art::Trailer, Some(2)),
        ];
        e.weitere = 7;
        let a = Ausgang::entschieden(&e);
        assert!(a.stdout.contains("\"funde\":[{\"stufe\":\"et.geheimnis\",\"aenderung\":3,\"commit\":null,\"datei\":\"a\\\"b\\\\c\\n.rs\",\"zeile\":null,\"art\":\"pem-kopf\",\"eintrag\":null},{\"stufe\":\"et.trailer\",\"aenderung\":null,\"commit\":2,\"datei\":null,\"zeile\":5,\"art\":\"trailer\",\"eintrag\":2}],\"weitere\":7,"));
        assert_eq!(a.stdout.matches('\n').count(), 1);
        // No blank outside the fixed reason text.
        assert!(!a.stdout.replace("Geheimnis gefunden", "").contains(' '));
    }
}

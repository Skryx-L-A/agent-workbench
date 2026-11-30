//! The codes and answers of the control pipe as values (contract, table "Fehlercodes der Steuer-Pipe").

use std::fmt::Write as _;

/// A code of the control pipe, in the order of its stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Code {
    /// Stage 1: more than 4096 bytes before the LF.
    ZuGross,
    /// Stage 2: no UTF-8, BOM, syntax error, duplicate key, no object, text after the object.
    JsonUngueltig,
    /// Stage 3: `op` missing, not a text, or not in the table.
    OpUnbekannt,
    /// Stage 4: a key outside the form of the op.
    SchluesselUnbekannt,
    /// Stage 5: a required field missing; for `peer` not exactly one of `tcp` and `pid`.
    SchluesselFehlt,
    /// Stage 6: a wrong JSON type, also `4242.0` instead of `4242`.
    TypFalsch,
    /// Stage 7: `sitzung` or `ordner` breaks its form.
    Form,
    /// Stage 8: `pid`, `lokal`, `fern` or a port outside its bounds; `ports` empty, longer than 4 or with a port twice.
    Grenze,
    /// Stage 9: no `projekt_neu` for this folder and this person.
    ProjektUnbekannt,
    /// Stage 10: `lauf_start` for a session that runs already.
    SitzungBesteht,
    /// Stage 11: `lauf_ende` or `lauf_zustand` for a session without a run.
    SitzungUnbekannt,
    /// Stage 12: the process fails the check of `lauf_start`.
    ProzessFalsch,
    /// Stage 13: a port without the listeners of rule 4, or allowed for another run already.
    PortFremd,
    /// Stage 14: `projekt_loeschen` while a job of the SID has a process.
    LaufLebt,
    /// Stage 15: no process to assign, another person, or no job of a run.
    PeerUnbekannt,
    /// Stage 16: `projekt_neu`, the helper does not answer.
    HelferFehlt,
    /// Stage 17: `projekt_loeschen`, the helper did not remove.
    AusnahmeBleibt,
    /// Stage 18: every other error.
    Intern,
}

impl Code {
    /// All codes, in the order of their stage.
    pub const ALLE: [Code; 18] = [
        Code::ZuGross,
        Code::JsonUngueltig,
        Code::OpUnbekannt,
        Code::SchluesselUnbekannt,
        Code::SchluesselFehlt,
        Code::TypFalsch,
        Code::Form,
        Code::Grenze,
        Code::ProjektUnbekannt,
        Code::SitzungBesteht,
        Code::SitzungUnbekannt,
        Code::ProzessFalsch,
        Code::PortFremd,
        Code::LaufLebt,
        Code::PeerUnbekannt,
        Code::HelferFehlt,
        Code::AusnahmeBleibt,
        Code::Intern,
    ];

    /// The stage of the code, 1 to 18.
    #[must_use]
    pub fn stufe(self) -> u8 {
        match self {
            Code::ZuGross => 1,
            Code::JsonUngueltig => 2,
            Code::OpUnbekannt => 3,
            Code::SchluesselUnbekannt => 4,
            Code::SchluesselFehlt => 5,
            Code::TypFalsch => 6,
            Code::Form => 7,
            Code::Grenze => 8,
            Code::ProjektUnbekannt => 9,
            Code::SitzungBesteht => 10,
            Code::SitzungUnbekannt => 11,
            Code::ProzessFalsch => 12,
            Code::PortFremd => 13,
            Code::LaufLebt => 14,
            Code::PeerUnbekannt => 15,
            Code::HelferFehlt => 16,
            Code::AusnahmeBleibt => 17,
            Code::Intern => 18,
        }
    }

    /// The code as it stands in an answer, such as `dienst.zu_gross`.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Code::ZuGross => "dienst.zu_gross",
            Code::JsonUngueltig => "dienst.json_ungueltig",
            Code::OpUnbekannt => "dienst.op_unbekannt",
            Code::SchluesselUnbekannt => "dienst.schluessel_unbekannt",
            Code::SchluesselFehlt => "dienst.schluessel_fehlt",
            Code::TypFalsch => "dienst.typ_falsch",
            Code::Form => "dienst.form",
            Code::Grenze => "dienst.grenze",
            Code::ProjektUnbekannt => "dienst.projekt_unbekannt",
            Code::SitzungBesteht => "dienst.sitzung_besteht",
            Code::SitzungUnbekannt => "dienst.sitzung_unbekannt",
            Code::ProzessFalsch => "dienst.prozess_falsch",
            Code::PortFremd => "dienst.port_fremd",
            Code::LaufLebt => "dienst.lauf_lebt",
            Code::PeerUnbekannt => "dienst.peer_unbekannt",
            Code::HelferFehlt => "dienst.helfer_fehlt",
            Code::AusnahmeBleibt => "dienst.ausnahme_bleibt",
            Code::Intern => "dienst.intern",
        }
    }
}

/// How the security job of a run stands (`lauf_zustand`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zustand {
    /// The job still has a process.
    Offen,
    /// The job emptied because its processes ended by themselves; the service did not close it.
    Leer,
    /// The service closed or ended the job itself, for another reason than `lauf_ende`.
    Geschlossen,
}

impl Zustand {
    /// The state as it stands in the answer.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Zustand::Offen => "offen",
            Zustand::Leer => "leer",
            Zustand::Geschlossen => "geschlossen",
        }
    }
}

/// One answer of the control pipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Antwort {
    /// `{"ok":true}` (`lauf_start`, `lauf_ende`, `projekt_loeschen`).
    Ok,
    /// `{"ok":true,"sid":…}` (`projekt_neu`).
    Projekt {
        /// The `AppContainer` SID of the project.
        sid: String,
    },
    /// `{"ok":true,"zustand":…}` (`lauf_zustand`).
    Zustand(Zustand),
    /// `{"ok":true,"pid":…,"start":…,"sid":…,"sitzung":…}` (`peer`).
    Peer {
        /// The process.
        pid: u32,
        /// Its start time as a FILETIME.
        start: u64,
        /// Its `AppContainer` SID.
        sid: String,
        /// The session of the job it lies in.
        sitzung: String,
    },
    /// `{"ok":false,"code":…}`.
    Fehler(Code),
}

/// A JSON text of `s`.
fn text(s: &str) -> String {
    serde_json::Value::String(s.to_owned()).to_string()
}

impl Antwort {
    /// The answer as one line of JSON with its LF; `ok` stands first.
    #[must_use]
    pub fn zeile(&self) -> Vec<u8> {
        let mut z = String::new();
        // `write!` into a `String` cannot fail.
        let _ = match self {
            Antwort::Ok => write!(z, r#"{{"ok":true}}"#),
            Antwort::Projekt { sid } => write!(z, r#"{{"ok":true,"sid":{}}}"#, text(sid)),
            Antwort::Zustand(zustand) => {
                write!(z, r#"{{"ok":true,"zustand":"{}"}}"#, zustand.text())
            }
            Antwort::Peer {
                pid,
                start,
                sid,
                sitzung,
            } => write!(
                z,
                r#"{{"ok":true,"pid":{pid},"start":{start},"sid":{},"sitzung":{}}}"#,
                text(sid),
                text(sitzung)
            ),
            Antwort::Fehler(code) => write!(z, r#"{{"ok":false,"code":"{}"}}"#, code.text()),
        };
        z.push('\n');
        z.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_stufen_zaehlen_von_1_bis_18_in_der_reihenfolge() {
        for (i, code) in Code::ALLE.iter().enumerate() {
            assert_eq!(usize::from(code.stufe()), i + 1, "{code:?}");
        }
    }

    #[test]
    fn jeder_code_hat_seinen_text() {
        let texte = [
            "zu_gross",
            "json_ungueltig",
            "op_unbekannt",
            "schluessel_unbekannt",
            "schluessel_fehlt",
            "typ_falsch",
            "form",
            "grenze",
            "projekt_unbekannt",
            "sitzung_besteht",
            "sitzung_unbekannt",
            "prozess_falsch",
            "port_fremd",
            "lauf_lebt",
            "peer_unbekannt",
            "helfer_fehlt",
            "ausnahme_bleibt",
            "intern",
        ];
        for (code, t) in Code::ALLE.iter().zip(texte) {
            assert_eq!(code.text(), format!("dienst.{t}"));
        }
    }

    #[test]
    fn die_antworten_als_zeilen() {
        assert_eq!(Antwort::Ok.zeile(), b"{\"ok\":true}\n");
        assert_eq!(
            Antwort::Projekt {
                sid: "S-1-15-2-1".into()
            }
            .zeile(),
            b"{\"ok\":true,\"sid\":\"S-1-15-2-1\"}\n"
        );
        assert_eq!(
            Antwort::Zustand(Zustand::Offen).zeile(),
            b"{\"ok\":true,\"zustand\":\"offen\"}\n"
        );
        assert_eq!(
            Antwort::Zustand(Zustand::Leer).zeile(),
            b"{\"ok\":true,\"zustand\":\"leer\"}\n"
        );
        assert_eq!(
            Antwort::Zustand(Zustand::Geschlossen).zeile(),
            b"{\"ok\":true,\"zustand\":\"geschlossen\"}\n"
        );
        assert_eq!(
            Antwort::Peer { pid: 4242, start: 133_000_000_000_000_000, sid: "S-1-15-2-9".into(), sitzung: "s-1".into() }
                .zeile(),
            b"{\"ok\":true,\"pid\":4242,\"start\":133000000000000000,\"sid\":\"S-1-15-2-9\",\"sitzung\":\"s-1\"}\n"
        );
        assert_eq!(
            Antwort::Fehler(Code::Grenze).zeile(),
            b"{\"ok\":false,\"code\":\"dienst.grenze\"}\n"
        );
    }

    #[test]
    fn eine_antwort_ist_gueltiges_json_auch_mit_sonderzeichen() {
        let z = Antwort::Projekt {
            sid: "a\"b\\c\n".into(),
        }
        .zeile();
        assert_eq!(z.last(), Some(&b'\n'));
        assert_eq!(z.iter().position(|b| *b == b'\n'), Some(z.len() - 1));
        let v: serde_json::Value = serde_json::from_slice(&z).expect("JSON");
        assert_eq!(v["sid"], "a\"b\\c\n");
        assert_eq!(v["ok"], true);
    }
}

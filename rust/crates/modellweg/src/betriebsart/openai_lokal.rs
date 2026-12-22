//! Mode 1 `openai-lokal` (contract 8, part B): its options (section 9), the stages that belong to it (path, method, body,
//! model), the exact request to the target and the tokens of the answer (section 10).

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

use super::Regeln;
use crate::aufruf::{PFAD_MAX, modell_ok, pfad_ok};
use crate::codes::Code;
use crate::http::Anfragekopf;
use crate::json::lies_streng;
use crate::schluessel::Schluessel;
use crate::tokens::Zaehler;
use crate::ziel::Ziel;

/// The options of this mode. Exactly one of `--schluessel-datei` and `--halter-ziel` (section 5.2, addendum of 18.12.2026).
pub const OPTIONEN: [&str; 4] = ["--ziel", "--modell", "--schluessel-datei", "--halter-ziel"];

/// The only path of the harness.
pub const PFAD: &str = "/v1/chat/completions";

/// The checked options of this mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Optionen {
    /// The target.
    pub ziel: Ziel,
    /// The one model let through.
    pub modell: String,
    /// The key file; `None` when the holder sets the key.
    pub schluessel_datei: Option<PathBuf>,
    /// The target of the holder whose key it sets (`--halter-ziel`, Linux only); `None` with a key file.
    pub halter_ziel: Option<String>,
}

impl Optionen {
    /// Takes the options out of `werte` and checks their form; `None` is `mw.aufruf`. Exactly one of the key file and
    /// the target of the holder; the target of the holder only under Linux.
    pub(crate) fn lies(werte: &mut BTreeMap<String, String>) -> Option<Self> {
        let [ziel, modell, datei, halter_ziel] = OPTIONEN.map(|name| werte.remove(name));
        let (ziel, modell) = (ziel?, modell?);
        if !modell_ok(&modell) {
            return None;
        }
        let (schluessel_datei, halter_ziel) = match (datei, halter_ziel) {
            (Some(d), None) if pfad_ok(&d, PFAD_MAX) => (Some(PathBuf::from(d)), None),
            (None, Some(h)) if cfg!(target_os = "linux") && halter_ziel_ok(&h) => (None, Some(h)),
            _ => return None,
        };
        let ziel = Ziel::lies(&ziel)?;
        // The holder way only for an `https` target; the loopback route keeps its file (section 5.2, addendum).
        if halter_ziel.is_some() && !ziel.tls {
            return None;
        }
        Some(Self {
            ziel,
            modell,
            schluessel_datei,
            halter_ziel,
        })
    }
}

/// The form of `--halter-ziel`: the name of a target in `halter.json`, `^[a-z0-9][a-z0-9._-]{0,63}$`.
fn halter_ziel_ok(name: &str) -> bool {
    let b = name.as_bytes();
    (1..=64).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// The one `Accept` of the harness that goes on: exactly one field, `application/json` or `text/event-stream`.
pub(crate) fn accept(kopf: &Anfragekopf) -> Option<&str> {
    let mut werte = kopf.werte("accept");
    match (werte.next(), werte.next()) {
        (Some(wert), None) if wert == "application/json" || wert == "text/event-stream" => {
            Some(wert)
        }
        _ => None,
    }
}

/// The rules of this mode for one process.
pub(crate) struct OpenaiLokal {
    modell: String,
}

impl OpenaiLokal {
    pub(crate) fn neu(modell: String) -> Self {
        Self { modell }
    }
}

impl Regeln for OpenaiLokal {
    fn pruefe_kopf(&self, kopf: &Anfragekopf) -> Result<(), Code> {
        if kopf.ziel != PFAD {
            Err(Code::PfadUnbekannt)
        } else if kopf.methode != "POST" {
            Err(Code::MethodeFalsch)
        } else {
            Ok(())
        }
    }

    fn pruefe_koerper(&self, koerper: &[u8]) -> Result<bool, Code> {
        let Some(Value::Object(objekt)) = lies_streng(koerper) else {
            return Err(Code::JsonUngueltig);
        };
        if objekt.get("model").and_then(Value::as_str) == Some(self.modell.as_str()) {
            Ok(objekt
                .get("tools")
                .and_then(Value::as_array)
                .is_some_and(|liste| !liste.is_empty()))
        } else {
            Err(Code::ModellNichtErlaubt)
        }
    }

    fn an_ziel(
        &self,
        kopf: &Anfragekopf,
        koerper: &[u8],
        ziel: &Ziel,
        schluessel: Option<&Schluessel>,
    ) -> Vec<u8> {
        let mut v = Vec::with_capacity(koerper.len() + 512);
        v.extend_from_slice(
            format!("POST {}/chat/completions HTTP/1.1\r\n", ziel.praefix).as_bytes(),
        );
        v.extend_from_slice(format!("Host: {}\r\n", ziel.host_kopf()).as_bytes());
        // Over the holder no key goes from here: the holder sets its header (section 5.2, addendum of 18.12.2026).
        if let Some(s) = schluessel {
            v.extend_from_slice(b"Authorization: Bearer ");
            v.extend_from_slice(s.bytes());
            v.extend_from_slice(b"\r\n");
        }
        v.extend_from_slice(b"Content-Type: application/json\r\n");
        if let Some(wert) = accept(kopf) {
            v.extend_from_slice(format!("Accept: {wert}\r\n").as_bytes());
        }
        v.extend_from_slice(
            format!(
                "Content-Length: {}\r\nConnection: close\r\n\r\n",
                koerper.len()
            )
            .as_bytes(),
        );
        v.extend_from_slice(koerper);
        v
    }

    fn zaehler(&self) -> Zaehler {
        Zaehler::neu()
    }
}

#[cfg(test)]
mod tests {
    use super::{OpenaiLokal, Regeln};
    // The request to the target needs a key read under Unix modes (0600, own uid); under Windows the key file has its own
    // check (`schluessel::lies` with the access list), so the helpers and the test of the request are Unix only.
    #[cfg(unix)]
    use crate::http::Anfragekopf;
    #[cfg(unix)]
    use crate::schluessel;
    #[cfg(unix)]
    use crate::ziel::Ziel;

    #[cfg(unix)]
    fn kopf(accept: &[&str]) -> Anfragekopf {
        Anfragekopf {
            methode: "POST".to_owned(),
            ziel: "/v1/chat/completions".to_owned(),
            felder: accept
                .iter()
                .map(|a| ("accept".to_owned(), (*a).to_owned()))
                .collect(),
        }
    }

    #[cfg(unix)]
    fn an_ziel(accept: &[&str]) -> String {
        let regeln = OpenaiLokal::neu("m".to_owned());
        let ziel = Ziel::lies("https://h:8/p/v1").expect("valid");
        let dir =
            std::env::temp_dir().join(format!("mw-unit-{}-{}", std::process::id(), accept.len()));
        std::fs::write(&dir, b"K\n").expect("write");
        let mut rechte = std::fs::metadata(&dir).expect("meta").permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut rechte, 0o600);
        std::fs::set_permissions(&dir, rechte).expect("chmod");
        let k = schluessel::lies(&dir, crate::os::eigene_uid()).expect("key");
        std::fs::remove_file(&dir).expect("remove");
        String::from_utf8(regeln.an_ziel(&kopf(accept), b"{}", &ziel, Some(&k))).expect("ascii")
    }

    #[cfg(unix)]
    #[test]
    fn accept_goes_out_only_alone_and_known() {
        let ohne = "POST /p/v1/chat/completions HTTP/1.1\r\nHost: h:8\r\nAuthorization: Bearer K\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
        assert_eq!(an_ziel(&[]), ohne);
        assert_eq!(an_ziel(&["text/html"]), ohne);
        assert_eq!(an_ziel(&["application/json", "application/json"]), ohne);
        assert!(an_ziel(&["application/json"]).contains("Accept: application/json\r\n"));
        assert!(an_ziel(&["text/event-stream"]).contains("Accept: text/event-stream\r\n"));
    }

    /// Over the holder the request carries no key header at all (section 5.2, addendum of 18.12.2026).
    #[cfg(unix)]
    #[test]
    fn over_the_holder_no_key_header_goes_out() {
        let regeln = OpenaiLokal::neu("m".to_owned());
        let ziel = Ziel::lies("https://h:8/p/v1").expect("valid");
        let k = Anfragekopf {
            methode: "POST".to_owned(),
            ziel: "/v1/chat/completions".to_owned(),
            felder: Vec::new(),
        };
        let a = String::from_utf8(regeln.an_ziel(&k, b"{}", &ziel, None)).expect("ascii");
        assert_eq!(
            a,
            "POST /p/v1/chat/completions HTTP/1.1\r\nHost: h:8\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"
        );
    }

    /// Exactly one of the key file and the target of the holder; the target of the holder has the form of a name.
    #[test]
    fn a_call_names_exactly_one_way_to_the_key() {
        use std::collections::BTreeMap;
        let werte = |paare: &[(&str, &str)]| -> BTreeMap<String, String> {
            let mut w: BTreeMap<String, String> =
                [("--ziel", "https://h.example:8443/v1"), ("--modell", "m")]
                    .iter()
                    .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                    .collect();
            for (a, b) in paare {
                w.insert((*a).to_owned(), (*b).to_owned());
            }
            w
        };
        let datei =
            super::Optionen::lies(&mut werte(&[("--schluessel-datei", "/k")])).expect("file");
        assert_eq!(datei.halter_ziel, None);
        assert!(super::Optionen::lies(&mut werte(&[])).is_none());
        assert!(
            super::Optionen::lies(&mut werte(&[
                ("--schluessel-datei", "/k"),
                ("--halter-ziel", "h.example")
            ]))
            .is_none()
        );
        let halter = super::Optionen::lies(&mut werte(&[("--halter-ziel", "h.example")]));
        if cfg!(target_os = "linux") {
            let h = halter.expect("holder");
            assert_eq!(
                (h.schluessel_datei, h.halter_ziel.as_deref()),
                (None, Some("h.example"))
            );
        } else {
            assert!(halter.is_none());
        }
        let mut loopback = werte(&[("--halter-ziel", "h.example")]);
        loopback.insert("--ziel".to_owned(), "http://127.0.0.1:11434/v1".to_owned());
        assert!(super::Optionen::lies(&mut loopback).is_none());
        let lang = "a".repeat(65);
        for falsch in ["", "H.example", ".a", "a/b", lang.as_str()] {
            assert!(!super::halter_ziel_ok(falsch), "{falsch}");
        }
    }

    #[test]
    fn the_model_must_be_a_text_equal_to_the_call() {
        let r = OpenaiLokal::neu("m".to_owned());
        assert_eq!(r.pruefe_koerper(br#"{"model":"m"}"#), Ok(false));
        assert!(r.pruefe_koerper(br#"{"model":["m"]}"#).is_err());
        assert!(r.pruefe_koerper(br#"{"x":{"model":"m"}}"#).is_err());
    }

    #[test]
    fn only_a_non_empty_list_of_tools_counts() {
        let r = OpenaiLokal::neu("m".to_owned());
        assert_eq!(
            r.pruefe_koerper(br#"{"model":"m","tools":[{"type":"function"}]}"#),
            Ok(true)
        );
        for ohne in [
            br#"{"model":"m","tools":[]}"#.as_slice(),
            br#"{"model":"m","tools":null}"#,
            br#"{"model":"m","tools":{"a":1}}"#,
            br#"{"model":"m","tools":"x"}"#,
            br#"{"model":"m","tool_choice":"auto"}"#,
            br#"{"model":"m","x":{"tools":[1]}}"#,
        ] {
            assert_eq!(r.pruefe_koerper(ohne), Ok(false), "{ohne:?}");
        }
        assert!(r.pruefe_koerper(br#"{"model":"x","tools":[1]}"#).is_err());
    }
}

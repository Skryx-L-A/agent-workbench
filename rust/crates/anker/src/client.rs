//! The client `werkbank-freigabe` (section 8.5): checks the owner of the endpoint before the first byte (section 3.6),
//! sends one line, hands back the answer.
//!
//! Call (proposal, the contract leaves the form open): exactly one argument, the request as a JSON object. The client
//! sends its RFC 8785 form.

use std::ffi::OsString;

use serde_json::Value;

use crate::codes::Code;
use crate::dienst::ZEILE_GRENZE;
use crate::json::{kanon, lies_streng};
use crate::stamm::{self, Ablage};

/// What the client needs from its platform.
pub trait Plattform: Ablage {
    /// Connects to the endpoint and measures the account of the server (`SO_PEERCRED`, `LOCAL_PEERCRED`, or the owner
    /// of the pipe instance); `None` if the endpoint is missing or does not answer.
    fn verbinden(&mut self) -> Option<String>;
    /// Sends one line on the connection and reads the answer line; `None` if no answer comes.
    fn senden(&mut self, zeile: &str) -> Option<Vec<u8>>;
}

/// The result of the client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ergebnis {
    /// The exit.
    pub exit: u8,
    /// The code: one of the client, or the code of the rejection (for stderr); `None` for exit 0.
    pub code: Option<String>,
    /// The answer line for stdout, if one came.
    pub antwort: Option<String>,
}

fn fehler(code: Code) -> Ergebnis {
    Ergebnis {
        exit: code.programm_exit(),
        code: Some(code.text().to_owned()),
        antwort: None,
    }
}

/// The request line from the arguments, or `None` for a wrong call.
#[must_use]
pub fn anfrage(argumente: &[OsString]) -> Option<String> {
    let [eins] = argumente else {
        return None;
    };
    let wert = lies_streng(eins.to_str()?.as_bytes())?;
    let zeile = kanon(&wert).filter(|_| wert.is_object())?;
    (zeile.len() <= ZEILE_GRENZE).then_some(zeile)
}

/// One run of the client.
pub fn client(p: &mut dyn Plattform, argumente: &[OsString]) -> Ergebnis {
    let Some(zeile) = anfrage(argumente) else {
        return fehler(Code::Aufruf);
    };
    // Without a valid root file the owner of the endpoint cannot be checked: the service counts as not genuine.
    let Ok(stamm) = stamm::laden(&*p) else {
        return fehler(Code::DienstUnecht);
    };
    let Some(server) = p.verbinden() else {
        return fehler(Code::NichtErreichbar);
    };
    if server != stamm.anker_konto {
        return fehler(Code::DienstUnecht);
    }
    let Some(antwort) = p.senden(&zeile) else {
        return fehler(Code::NichtErreichbar);
    };
    let Some(wert) = lies_streng(&antwort) else {
        return fehler(Code::NichtErreichbar);
    };
    let text = String::from_utf8_lossy(&antwort).into_owned();
    if wert.get("ok") == Some(&Value::Bool(true)) {
        return Ergebnis {
            exit: 0,
            code: None,
            antwort: Some(text),
        };
    }
    let code = wert
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("anker.intern");
    Ergebnis {
        exit: 1,
        code: Some(code.to_owned()),
        antwort: Some(text),
    }
}

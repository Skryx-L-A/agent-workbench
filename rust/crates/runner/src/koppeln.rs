//! `wb-runner koppeln` (contract `runner`, sections 2.3 and 3.1; contract vergabe, section 3.2): the request `kopplung` with
//! the one-time code and the public device key, after the answer `wartet` the fingerprint of the device key for the human, then
//! `kopplung_stand` every 2 s until a human confirmed or refused at the assignment point, at most 600 s. The key of the
//! assignment point counts only when its sha256 begins with the second part of the code, and the answer `gekoppelt` only when
//! that key signed it, bound to this device and this request (contract vergabe, section 15). The answers before it are not
//! checked: the runner has no key of the assignment point yet, and they store nothing and strike no outcome. Network, clock,
//! wait and display are parameters, so that the course runs without any of them.

use std::time::Duration;

use serde_json::{Value, json};
use vergabe::form::{
    Signierer, antwort_gilt, fingerabdruck, geraet_von, ist_kopplung, ist_kopplungscode,
    ist_person, lies_streng, schluessel_lesen, schluessel_text, text, unterschreiben,
};

use crate::ablauf::{Transport, Uhr};
use crate::codes::Code;
use crate::zustand::Kopplung;

/// The longest wait for the confirmation of a human, in ms.
pub const KOPPLUNG_FRIST_MS: i64 = 600_000;

/// The pause between two `kopplung_stand`.
pub const ABSTAND: Duration = Duration::from_secs(2);

/// The device for the coupling: its public key and its signer.
pub struct Geraet<'a> {
    /// The public device key.
    pub oeffentlich: [u8; 32],
    /// The signer with the private device key.
    pub signierer: &'a dyn Signierer,
}

fn senden(
    server: &mut dyn Transport,
    s: &dyn Signierer,
    obj: Value,
) -> Option<serde_json::Map<String, Value>> {
    let Value::Object(o) = obj else {
        return None;
    };
    let signiert = unterschreiben(o, s)?;
    let bytes = formate::kette::kanonisch(&Value::Object(signiert)).ok()?;
    let roh = server.senden(bytes.as_bytes()).ok()?;
    match lies_streng(&roh)? {
        Value::Object(a) => Some(a),
        _ => None,
    }
}

fn ok(a: &serde_json::Map<String, Value>) -> bool {
    a.get("ok") == Some(&Value::Bool(true))
}

/// The whole course of a coupling. `Ok` is the coupling to save (with the last `folge`). After the answer `wartet` and before
/// the first `kopplung_stand`, `anzeigen` gets the fingerprint of the device key once (contract vergabe, section 3.2, step 3);
/// the program prints it as one line on stdout.
///
/// # Errors
/// [`Code::Aufruf`] for a code out of form; [`Code::Server`] when the first request gets no answer; [`Code::KopplungAbgelehnt`];
/// [`Code::KopplungFrist`]; [`Code::ServerSchluessel`]; [`Code::Antwort`] for an answer `gekoppelt` without the signature of
/// its key or bound to another device or request.
pub fn koppeln(
    code: &str,
    geraet: &Geraet<'_>,
    uhr: &dyn Uhr,
    server: &mut dyn Transport,
    warten: &mut dyn FnMut(Duration),
    anzeigen: &mut dyn FnMut(&str),
) -> Result<Kopplung, Code> {
    if !ist_kopplungscode(code) {
        return Err(Code::Aufruf);
    }
    let praefix = code.rsplit('-').next().unwrap_or_default();
    let kennung = geraet_von(&geraet.oeffentlich);
    let beginn = uhr.jetzt_ms();
    let mut folge = 1;
    let a = senden(
        server,
        geraet.signierer,
        json!({"art": "kopplung", "fassung": 1, "code": code, "schluessel": schluessel_text(&geraet.oeffentlich),
            "folge": folge, "zeit_ms": beginn}),
    )
    .ok_or(Code::Server)?;
    if !ok(&a) {
        return Err(Code::KopplungAbgelehnt);
    }
    if text(a.get("ergebnis")) != Some("wartet") {
        return Err(Code::Server);
    }
    let kopplung = text(a.get("kopplung"))
        .filter(|k| ist_kopplung(k))
        .ok_or(Code::Server)?
        .to_owned();
    // The human compares this with the fingerprint in the surface before confirming (contract vergabe, section 3.2, step 4).
    anzeigen(&fingerabdruck(&geraet.oeffentlich));
    loop {
        if uhr.jetzt_ms().saturating_sub(beginn) >= KOPPLUNG_FRIST_MS {
            return Err(Code::KopplungFrist);
        }
        warten(ABSTAND);
        folge += 1;
        let Some(a) = senden(
            server,
            geraet.signierer,
            json!({"art": "kopplung_stand", "fassung": 1, "kopplung": kopplung, "geraet": kennung, "folge": folge,
                "zeit_ms": uhr.jetzt_ms()}),
        ) else {
            // No answer: try again until the deadline.
            continue;
        };
        if !ok(&a) {
            return Err(match text(a.get("code")) {
                Some("vg.kopplung_abgelaufen") => Code::KopplungFrist,
                _ => Code::KopplungAbgelehnt,
            });
        }
        match text(a.get("ergebnis")) {
            Some("wartet") => {}
            Some("gekoppelt") => {
                let person = text(a.get("person"))
                    .filter(|p| ist_person(p))
                    .ok_or(Code::Server)?;
                let schluessel = text(a.get("schluessel"))
                    .and_then(schluessel_lesen)
                    .ok_or(Code::Server)?;
                if !formate::kette::sha256_hex(&schluessel).starts_with(praefix) {
                    return Err(Code::ServerSchluessel);
                }
                // The first answer that the key of the coupling can check (contract vergabe, section 15).
                antwort_gilt(&a, &kennung, folge, &schluessel).map_err(|_| Code::Antwort)?;
                return Ok(Kopplung {
                    person: person.to_owned(),
                    geraet: kennung,
                    server_schluessel: schluessel,
                    folge,
                });
            }
            _ => return Err(Code::Server),
        }
    }
}

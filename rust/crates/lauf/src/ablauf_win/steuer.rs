//! Steps 6c and 6d of "Lauf starten" under Windows (contract windows-einschluss, "Ablauf in „Lauf starten“ unter Windows" and
//! "Steuer-Pipe des Plattformdienstes"): the control pipe of the platform service, `projekt_neu`, and the app container profile
//! of the person and the project.
//!
//! Step 6c takes the SID of the platform service from the system ([`SteuerSystem::steuer_oeffnen`]). The pipe itself is opened
//! with the first request, and its owner is checked against that SID before the first byte goes out (`winsys::steuer_anfrage`),
//! so a pipe of another owner never sees the request. Step 6d sends `projekt_neu` with the folder key of step 6b, makes or
//! opens the profile ([`SteuerSystem::profil`]) and requires the SID of the answer to be the SID of the profile. Every fault is
//! 69 `lauf.einschluss_fehlt`; the reason is not shown (contract 1, the one line of stderr).
//!
//! The grants of step 6d (work folder, program folders, the parent chains for the capability, window station and desktop) are
//! not built here yet: the start ends at them fail closed ([`crate::plattform::luecke`]). This module holds no `unsafe` and no
//! call of the system; every call goes through the trait.

use crate::fehler::{Fehler, Schritt};

/// The connection to the control pipe of the platform service, whose owner the system named in step 6c.
pub trait Steuerweg {
    /// One request line `zeile` (without LF) and its answer line (without LF). `None` for every error: the pipe is missing or
    /// busy past the limit, its owner is not the platform service, the service closed without an answer, or the time ran out.
    fn anfrage(&mut self, zeile: &[u8]) -> Option<Vec<u8>>;
}

/// The project of the run after step 6d: the app container of the person and the folder key, and its SID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Projekt {
    /// The name of the app container, `wb.` and 32 lower-case hex digits (`winsys::appcontainer_name`).
    pub name: String,
    /// The SID of the app container in text form, as the platform service and the profile name it.
    pub sid: String,
}

/// The calls of the system of steps 6c and 6d.
pub trait SteuerSystem {
    /// The connection of step 6c.
    type Steuer: Steuerweg;

    /// Step 6c: the SID of the account of the platform service (`NT SERVICE\wb-plattform`) from the system, as the owner every
    /// request checks. `None` when the system does not know the account.
    fn steuer_oeffnen(&self) -> Option<Self::Steuer>;

    /// Step 6d: makes the app container profile of the own user and the folder key `schluessel`, or opens the one that exists,
    /// and returns its name and SID (`winsys::appcontainer_name` and `winsys::profil_anlegen`). `None` for every error.
    fn profil(&self, schluessel: &str) -> Option<Projekt>;
}

/// The request `projekt_neu` for the folder key `schluessel` (contract windows-einschluss, table of the control pipe).
#[must_use]
pub fn projekt_neu_zeile(schluessel: &str) -> String {
    serde_json::json!({"op": "projekt_neu", "ordner": schluessel}).to_string()
}

/// Whether `text` is the text form of an app container SID: `S-1-15-2-` and seven sub-authorities, each a decimal number of
/// 32 bits in its shortest form (no sign, no leading zero).
#[must_use]
pub fn appcontainer_sid_form(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("S-1-15-2-") else {
        return false;
    };
    let teile: Vec<&str> = rest.split('-').collect();
    teile.len() == 7
        && teile
            .iter()
            .all(|t| t.parse::<u32>().is_ok_and(|n| n.to_string() == *t))
}

/// The SID of a successful answer to `projekt_neu`: exactly the object `{"ok":true,"sid":"<SID>"}` with an app container SID
/// ([`appcontainer_sid_form`]). `None` for every other answer: an error of the service (`{"ok":false,"code":…}`), a missing
/// or further field, another type, a SID of another form, a text that is no JSON.
#[must_use]
pub fn sid_aus_antwort(antwort: &[u8]) -> Option<String> {
    let wert: serde_json::Value = serde_json::from_slice(antwort).ok()?;
    let objekt = wert.as_object()?;
    if objekt.len() != 2 || objekt.get("ok") != Some(&serde_json::Value::Bool(true)) {
        return None;
    }
    let sid = objekt.get("sid")?.as_str()?;
    appcontainer_sid_form(sid).then(|| sid.to_owned())
}

/// Whether `schluessel` has the form of a folder key: 64 lower-case hex digits (step 6b gives no other; checked again, since
/// the key goes to the service and into the name of the app container).
fn schluessel_form(schluessel: &str) -> bool {
    schluessel.len() == 64
        && schluessel
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether `name` has the form of the name of an app container of the workbench: `wb.` and 32 lower-case hex digits (the form
/// the starter of the service takes, contract `dienst`, section 21a point 5, form `geerbt`).
#[must_use]
pub fn name_form(name: &str) -> bool {
    name.strip_prefix("wb.").is_some_and(|h| {
        h.len() == 32
            && h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// Steps 6c and 6d up to the grants, in the order of the contract: the SID of the platform service, `projekt_neu` with the
/// folder key `schluessel` of step 6b, then the profile. The SID of the answer must be the SID of the profile; a difference
/// means that the service and this program derive another container for the same project, and nothing of it may run.
///
/// Returns the connection, held for the later requests of the run, and the project.
///
/// # Errors
/// `lauf.einschluss_fehlt` (69) for every fault: a key out of form, no SID of the service, no answer or a refusal of the
/// service, an answer out of form, no profile, two different SIDs.
pub fn schritte_6c_6d<S: SteuerSystem>(
    sys: &S,
    schluessel: &str,
) -> Result<(S::Steuer, Projekt), Fehler> {
    if !schluessel_form(schluessel) {
        return Err(Fehler::EinschlussFehlt.im_schritt(Schritt::Steuer));
    }
    // step 6c
    let mut steuer = sys
        .steuer_oeffnen()
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Steuer))?;
    // step 6d: the project at the service (the same effect when it exists), then the profile. The pipe opens with the request:
    // when the exchange fails (no pipe, busy past the limit, a foreign owner, closed without an answer), the cause is the pipe
    // of step 6c; a refusal or an answer out of form is 6d
    let antwort = steuer
        .anfrage(projekt_neu_zeile(schluessel).as_bytes())
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Steuer))?;
    let sid = sid_aus_antwort(&antwort)
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Projekt))?;
    let projekt = sys
        .profil(schluessel)
        .ok_or_else(|| Fehler::EinschlussFehlt.im_schritt(Schritt::Profil))?;
    if !name_form(&projekt.name) || projekt.sid != sid {
        return Err(Fehler::EinschlussFehlt.im_schritt(Schritt::Profil));
    }
    Ok((steuer, projekt))
}

#[cfg(test)]
mod tests;

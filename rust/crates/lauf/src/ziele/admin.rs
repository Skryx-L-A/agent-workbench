//! The values of the admins in step 4b (contract 2, section "Vorgabe der Firma fuer die Netzziele", points "Werte der Admins"
//! and "Vergleich in Schritt 4b"; decision of the orchestrator, 03.12.2026): the settings file of the user may strike or narrow
//! the values of the level `firma`, never widen one.
//!
//! The measure is the loader of the levels ([`regelebenen::einstellungsdatei::schreiben`]): from the bytes of the settings file
//! of the user and the state of the company default it computes the file as it may be at most under the values of the firm
//! (the "Soll"). It writes nothing. The file of the user may widen nothing against the Soll, in this order:
//!
//! 1. Every tool of `harness.copilot.werkzeuge_ohne_rueckfrage` stands in the list of the Soll and in the list of `vorgabe.json`
//!    at the same place (the level `firma` carries only the switch, the list of `vorgabe.json` limits the content).
//! 2. For harness, route and model of the start the allowed efforts of the file are a subset of the allowed efforts of the
//!    Soll. Only the result counts: a struck limit that widens a choice is caught.
//! 3. Every network target of the file stands at the same route in the Soll. That hits only the targets of the telemetry,
//!    because the loader removes only them.
//!
//! The first hit ends the start with `lauf.vorgabe_admin_erweitert` (78). Without a company default there are no values of
//! the firm: no effort is selectable, the list must be empty, no target of the telemetry. With a company default of wrong
//! rights or a link the same holds, but a file that carries such a value ends with `lauf.vorgabe_unsicher` (78). An invalid
//! company default (a value outside the catalogue or an error of the reader) ends every start with `lauf.vorgabe_unsicher`,
//! also one with a file of version 1 (contract 2, "Fehler beim Bezug und im Lader"; decision of the orchestrator, 04.12.2026).
//!
//! The rule takes the state of the company default as a parameter ([`Firmenstand`]); the reader of the file is not part of it.
//! It is the crate `vorgabe-leser`, mapped onto the state by [`crate::ziele::firma`].

use einstellungen::{Einstellungen, Netzziel};
use regelebenen::Stand;
use regelebenen::einstellungsdatei::{Dateifehler, schreiben};

use crate::fehler::Fehler;

/// The state of the company default as the reader found it.
#[derive(Debug, Clone, PartialEq)]
pub enum Firmenstand {
    /// The file was read with the right rights and its values are valid: the state with its values of the level `firma`
    /// (empty `admins` and `leseklassen`; this program needs no pseudonym).
    Da(Stand),
    /// There is no company default: no values of the firm.
    Fehlt,
    /// The company default has wrong rights or is a link: no values of the firm, and a file that carries one of them ends
    /// with `lauf.vorgabe_unsicher`.
    Unsicher,
    /// The company default is invalid: a value of the firm outside the catalogue (`ebenen.firmenwert_ungueltig`) or an error
    /// of the reader while loading it (H4). Every start ends with `lauf.vorgabe_unsicher`, whatever the file carries, because
    /// the service then refuses every start too.
    Ungueltig,
}

/// The values of the admins for step 4b: the bytes of the settings file of the user and the state of the company default.
#[derive(Debug, Clone, Copy)]
pub struct Bezug<'a> {
    /// The bytes of the settings file of the user, the same bytes step 3 checked.
    pub datei: &'a [u8],
    /// The state of the company default.
    pub firma: &'a Firmenstand,
}

/// Harness, route and model of the start; only their efforts count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tripel<'a> {
    /// The harness of the start.
    pub harness: &'a str,
    /// The key of the route of the start.
    pub route: &'a str,
    /// The model of the start; the empty text without one.
    pub modell: &'a str,
}

/// The comparison of step 4b for the values of the admins. `nutzer` is the settings file of the user read from `bezug.datei`,
/// `vorgabe` the default of the firm for the route table (`vorgabe.json`), `start` the triple of the start.
///
/// # Errors
/// `lauf.vorgabe_admin_erweitert` for the first widened value (list, then effort, then target), also when the values of the
/// firm cannot be carried by the file; `lauf.vorgabe_unsicher` when the company default is [`Firmenstand::Unsicher`] and the
/// file carries a block `effort` with limits, a list without asking that is not empty, or a target of the telemetry, and
/// always when it is [`Firmenstand::Ungueltig`]; `lauf.intern` when the bytes do not give the file `nutzer` was read from.
pub fn pruefen(
    bezug: Bezug<'_>,
    nutzer: &Einstellungen,
    vorgabe: &Einstellungen,
    start: Tripel<'_>,
) -> Result<(), Fehler> {
    let leer = Stand::default();
    let (stand, unsicher) = match bezug.firma {
        Firmenstand::Da(s) => (s, false),
        Firmenstand::Fehlt => (&leer, false),
        Firmenstand::Unsicher => (&leer, true),
        // before the version: the service refuses every start, `lauf` may not be wider
        Firmenstand::Ungueltig => return Err(Fehler::VorgabeUnsicher),
    };
    // version 1 carries neither the block `effort` nor the block `harness` nor targets: nothing to widen
    let Some(soll) = soll(bezug.datei, stand)? else {
        return Ok(());
    };
    if unsicher {
        let traegt = !nutzer.effort_grenzen().is_empty()
            || !nutzer.copilot_ohne_rueckfrage().is_empty()
            || !ziele_im_soll(nutzer, &soll);
        return if traegt {
            Err(Fehler::VorgabeUnsicher)
        } else {
            Ok(())
        };
    }
    // 1. the list without asking
    let liste_gut = nutzer.copilot_ohne_rueckfrage().iter().all(|w| {
        soll.copilot_ohne_rueckfrage().contains(w) && vorgabe.copilot_ohne_rueckfrage().contains(w)
    });
    // 2. the efforts of the start
    let erlaubt = soll.efforts(start.harness, start.route, start.modell);
    let effort_gut = nutzer
        .efforts(start.harness, start.route, start.modell)
        .iter()
        .all(|e| erlaubt.contains(e));
    // 3. the targets
    if liste_gut && effort_gut && ziele_im_soll(nutzer, &soll) {
        Ok(())
    } else {
        Err(Fehler::VorgabeAdminErweitert)
    }
}

/// The Soll: the file of the loader, read after contract 2. `None` for a file of version 1.
fn soll(datei: &[u8], stand: &Stand) -> Result<Option<Einstellungen>, Fehler> {
    // without a person (`None`): step 4b compares no field `herabstufen`, so its value does not change the result
    match schreiben(datei, stand, None) {
        Ok(bytes) => einstellungen::lesen(&bytes)
            .map(Some)
            .map_err(|_| Fehler::Intern),
        Err(Dateifehler::Fassung(1)) => Ok(None),
        Err(Dateifehler::Eingabe(_) | Dateifehler::Fassung(_)) => Err(Fehler::Intern),
        // a value of the firm outside its line of the catalogue: the reader hands such a state over as `Ungueltig`; one that
        // reaches this point leaves no Soll, so the start ends (fail closed)
        Err(Dateifehler::Wert(_)) => Err(Fehler::VorgabeUnsicher),
        // the file cannot carry a value of the firm (such as a limit of a class it does not name): no Soll, fail closed
        Err(Dateifehler::NichtTragbar(_)) => Err(Fehler::VorgabeAdminErweitert),
    }
}

/// Whether every network target of every route of `nutzer` stands at the same route of `soll`.
fn ziele_im_soll(nutzer: &Einstellungen, soll: &Einstellungen) -> bool {
    nutzer.routen().iter().all(|r| {
        let ziele: &[Netzziel] = soll.route(r.schluessel()).map_or(&[], |s| s.netzziele());
        r.netzziele().iter().all(|z| ziele.contains(z))
    })
}

#[cfg(test)]
mod tests;

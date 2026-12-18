//! The program `einschluss-loeschen` (contract windows-einschluss, section "Programm `einschluss-loeschen`", the table of the
//! control pipe, op `projekt_loeschen`, and finding K2 of the addendum of 01.12.2026, point "Roher Schlüssel"): deletes the
//! enclosure of a project of the person; the working folder and its content stay.
//!
//! Two forms of the call, as the person:
//! - `einschluss-loeschen <arbeitsordner>`: the working folder is opened as a folder (`winsys::ordner_oeffnen`), must not be
//!   redirected (`winsys::nicht_umgelenkt`, as step 5 of the starter), and the folder key comes from the final path of the handle
//!   (`winsys::ordner_schluessel_von`, addendum of 30.11.2026, test vector `fallregel.txt`), the same way the starter forms it.
//!   Only the grant on the working folder is taken out, with the entries on the certificate stores of the person; the program
//!   folders carry no grant of a project (the package gives them to all app containers, read and execute).
//! - `einschluss-loeschen --schluessel <64 lower-case hex>`: the key itself, for a project whose folder no longer exists; no
//!   grants on folders are taken out in this form, since there is no folder (K2), so the entry on the objects of the person of an
//!   agent stays too; the entries on the certificate stores of the
//!   person are (`winsys::zertifikatspeicher_entfernen`, contract windows-einschluss, addendum "Zertifikatsspeicher der
//!   Person").
//!
//! The order: `projekt_loeschen` at the platform service; only on exactly `{"ok":true}` the grants of the project on the folders
//! and the certificate stores (`winsys::freigaben_entfernen`; in the second form the stores alone), the window grant of the own session (`winsys::fensterfreigabe_entfernen`,
//! addendum "Sperre der Fensterfreigabe") and the app container profile (`winsys::profil_loeschen`). Every other answer leaves
//! everything standing. Repeatable: the service answers `{"ok":true}` for a project that is missing already, and each removal of
//! `winsys` counts a missing entry as success. Cleaning up exists only here, never at the start of the service.
//!
//! This module holds no call of the system; every call goes through [`LoeschSystem`]. Under Windows the program implements it
//! with `winsys` (`src/bin/einschluss_loeschen.rs`); the tests use a stand-in, on every system.

use std::ffi::OsString;

use crate::ablauf_win::steuer::Steuerweg;

/// The faults of the program with their exit code, code and fixed reason (contract, table of `einschluss-loeschen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loeschfehler {
    /// 64: not exactly one path (or `--schluessel` and one key).
    Aufruf,
    /// 65: the working folder or the key has not its form, the folder cannot be opened or is redirected.
    OrdnerForm,
    /// 69: the platform service is not reachable (its account unknown, no pipe, no answer within the limit).
    DienstFehlt,
    /// 75: a run of the project lives (`dienst.lauf_lebt`).
    LaufLebt,
    /// 75: the helper did not remove the exception (`dienst.ausnahme_bleibt`); exception and block stay.
    AusnahmeBleibt,
    /// 70: every other fault, with the place it came from ([`Stelle`]).
    Intern(Stelle),
}

/// Where a 70 `loeschen.intern` came from, as a fixed word at the end of the line: no path, no SID, no name, no code of the
/// system. Without it every 70 reads the same, and a failure in the field cannot be told apart (decision of the orchestrator,
/// 12.12.2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stelle {
    /// The final path of the open folder is missing or has not the form of a local Windows path.
    Endpfad,
    /// The folder key of the open folder is missing or has not its form.
    Schluessel,
    /// The app container of the own user and the key could not be formed.
    Container,
    /// The service answered something other than `{"ok":true}`, `dienst.lauf_lebt` and `dienst.ausnahme_bleibt`.
    Antwort,
    /// Taking out the grants on the working folder or on the certificate stores of the person failed.
    Freigaben,
    /// Taking out the window grant failed.
    Fenster,
    /// Deleting the app container profile failed.
    Profil,
    /// A panic in the program, caught by [`loeschen_gefangen`]: an unexpected state that no other place names.
    Panik,
}

impl Stelle {
    /// All places, in the order of the program.
    pub const ALLE: [Stelle; 8] = [
        Stelle::Endpfad,
        Stelle::Schluessel,
        Stelle::Container,
        Stelle::Antwort,
        Stelle::Freigaben,
        Stelle::Fenster,
        Stelle::Profil,
        Stelle::Panik,
    ];

    /// The fixed word of the place (ASCII, lower case).
    #[must_use]
    pub const fn wort(self) -> &'static str {
        match self {
            Self::Endpfad => "endpfad",
            Self::Schluessel => "schluessel",
            Self::Container => "container",
            Self::Antwort => "antwort",
            Self::Freigaben => "freigaben",
            Self::Fenster => "fenster",
            Self::Profil => "profil",
            Self::Panik => "panik",
        }
    }
}

impl Loeschfehler {
    /// The exit code.
    #[must_use]
    pub const fn exitcode(self) -> u8 {
        match self {
            Self::Aufruf => 64,
            Self::OrdnerForm => 65,
            Self::DienstFehlt => 69,
            Self::LaufLebt | Self::AusnahmeBleibt => 75,
            Self::Intern(_) => 70,
        }
    }

    /// The code of the contract.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Aufruf => "loeschen.aufruf",
            Self::OrdnerForm => "loeschen.ordner_form",
            Self::DienstFehlt => "loeschen.dienst_fehlt",
            Self::LaufLebt => "loeschen.lauf_lebt",
            Self::AusnahmeBleibt => "loeschen.ausnahme_bleibt",
            Self::Intern(_) => "loeschen.intern",
        }
    }

    /// The fixed reason (ASCII) of the contract.
    #[must_use]
    pub const fn grund(self) -> &'static str {
        match self {
            Self::Aufruf => "genau ein Pfad erwartet",
            Self::OrdnerForm => "Arbeitsordner ungueltig",
            Self::DienstFehlt => "Plattformdienst nicht erreichbar",
            Self::LaufLebt => "Lauf lebt noch",
            Self::AusnahmeBleibt => "Ausnahme nicht entfernt, Sperre bleibt",
            Self::Intern(_) => "interner Fehler",
        }
    }

    /// The one line of stderr, `<code>: <grund>` with LF (as contract 1); for 70 the place follows,
    /// `loeschen.intern: interner Fehler (stelle=<wort>)`.
    #[must_use]
    pub fn zeile(self) -> String {
        match self {
            Self::Intern(s) => format!("{}: {} (stelle={})\n", self.code(), self.grund(), s.wort()),
            _ => format!("{}: {}\n", self.code(), self.grund()),
        }
    }
}

/// What the call names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ziel {
    /// A working folder in the form of a Windows path.
    Ordner(String),
    /// A folder key, 64 lower-case hex characters.
    Schluessel(String),
}

/// The flag of the second form.
pub const SCHLUESSEL: &str = "--schluessel";

/// Whether `text` has the form of a folder key: 64 lower-case hex characters.
#[must_use]
pub fn schluessel_form(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The arguments after the name of the program: exactly one Windows path, or `--schluessel` and one key.
///
/// # Errors
/// 64 [`Loeschfehler::Aufruf`] for any other number of arguments, and for two arguments whose first is not `--schluessel`;
/// 65 [`Loeschfehler::OrdnerForm`] for a path without the form of a Windows path (`winpfad::ist_windows_pfad`; also text that
/// is no UTF-8) and for a key without its form. `--schluessel` alone is one argument, so it is read as a path and ends with 65.
pub fn aufruf(args: &[OsString]) -> Result<Ziel, Loeschfehler> {
    match args {
        [pfad] => pfad
            .to_str()
            .filter(|p| winpfad::ist_windows_pfad(p))
            .map(|p| Ziel::Ordner(p.to_owned()))
            .ok_or(Loeschfehler::OrdnerForm),
        [flag, schluessel] if flag == SCHLUESSEL => schluessel
            .to_str()
            .filter(|s| schluessel_form(s))
            .map(|s| Ziel::Schluessel(s.to_owned()))
            .ok_or(Loeschfehler::OrdnerForm),
        _ => Err(Loeschfehler::Aufruf),
    }
}

/// The request `projekt_loeschen` for the folder key `schluessel` (contract, table of the control pipe).
#[must_use]
pub fn zeile(schluessel: &str) -> String {
    serde_json::json!({"op": "projekt_loeschen", "ordner": schluessel}).to_string()
}

/// The judgement of the answer to `projekt_loeschen`: `Ok` only for exactly the object `{"ok":true}`.
///
/// # Errors
/// 75 [`Loeschfehler::LaufLebt`] for exactly `{"ok":false,"code":"dienst.lauf_lebt"}`, 75 [`Loeschfehler::AusnahmeBleibt`] for
/// exactly `{"ok":false,"code":"dienst.ausnahme_bleibt"}`; 70 [`Loeschfehler::Intern`] with [`Stelle::Antwort`] for every other answer (another code such
/// as `dienst.intern`, a further field, another type, no JSON).
pub fn urteil(antwort: &[u8]) -> Result<(), Loeschfehler> {
    let wert: serde_json::Value =
        serde_json::from_slice(antwort).map_err(|_| Loeschfehler::Intern(Stelle::Antwort))?;
    if wert == serde_json::json!({"ok": true}) {
        return Ok(());
    }
    if wert == serde_json::json!({"ok": false, "code": "dienst.lauf_lebt"}) {
        return Err(Loeschfehler::LaufLebt);
    }
    if wert == serde_json::json!({"ok": false, "code": "dienst.ausnahme_bleibt"}) {
        return Err(Loeschfehler::AusnahmeBleibt);
    }
    Err(Loeschfehler::Intern(Stelle::Antwort))
}

/// The app container of the project: its name and SID in text form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    /// `wb.` and 32 lower-case hex digits (`winsys::appcontainer_name` of the own SID and the key).
    pub name: String,
    /// The SID of the name (`winsys::appcontainer_sid`).
    pub sid: String,
}

/// The calls of the system of `einschluss-loeschen`.
pub trait LoeschSystem {
    /// The open working folder, held up to the end of the grants.
    type Griff;
    /// The connection to the control pipe.
    type Steuer: Steuerweg;

    /// Opens the working folder `pfad` as a folder (`winsys::ordner_oeffnen`); `None` for every refusal.
    fn ordner_oeffnen(&self, pfad: &str) -> Option<Self::Griff>;
    /// The open folder is the entry at `pfad` without a redirection (`winsys::nicht_umgelenkt`); `false` for every error.
    fn nicht_umgelenkt(&self, pfad: &str, griff: &Self::Griff) -> bool;
    /// The final path of the open folder (`winsys::kanonisch`), with the prefix `\\?\`; `None` for every error.
    fn endpfad(&self, griff: &Self::Griff) -> Option<String>;
    /// The folder key of the open folder (`winsys::ordner_schluessel_von`); `None` for every error.
    fn schluessel(&self, griff: &Self::Griff) -> Option<String>;
    /// The app container of the own user and the key `schluessel`, without making a profile; `None` for every error.
    fn container(&self, schluessel: &str) -> Option<Container>;
    /// The connection of the control pipe with the SID of the platform service as the owner; `None` when the system does not
    /// know the account.
    fn steuer_oeffnen(&self) -> Option<Self::Steuer>;
    /// `winsys::freigaben_entfernen` for `sid` on the working folder alone, with the certificate stores of the person; `false`
    /// for every error.
    fn freigaben_entfernen(&self, sid: &str, arbeitsordner: &str) -> bool;
    /// Takes the entry of `sid` back from the object folder of the person that the record of the agent in `arbeitsordner` names
    /// (contract windows-einschluss, addendum "Eigener Git-Ordner des Agenten", point 1); `true` when there is none, `false` for
    /// every error.
    fn objekte_entziehen(&self, sid: &str, arbeitsordner: &str) -> bool;
    /// The second form: `winsys::zertifikatspeicher_entfernen` for `sid`, the entries on the certificate stores of the person
    /// alone; `false` for every error.
    fn speicher_entfernen(&self, sid: &str) -> bool;
    /// `winsys::fensterfreigabe_entfernen` for `sid`; `false` for every error.
    fn fenster_entfernen(&self, sid: &str) -> bool;
    /// `winsys::profil_loeschen` for `name`; `false` for every error.
    fn profil_loeschen(&self, name: &str) -> bool;
}

/// The working folder of the first form after its checks, with its open handle.
struct Ordner<G> {
    _griff: G,
    endpfad: String,
}

/// The working folder of the first form: open, not redirected, the final path in drive form, the key. Nothing changes here.
fn ordner_pruefen<S: LoeschSystem>(
    sys: &S,
    pfad: &str,
) -> Result<(Ordner<S::Griff>, String), Loeschfehler> {
    let griff = sys.ordner_oeffnen(pfad).ok_or(Loeschfehler::OrdnerForm)?;
    if !sys.nicht_umgelenkt(pfad, &griff) {
        return Err(Loeschfehler::OrdnerForm);
    }
    let endpfad = sys
        .endpfad(&griff)
        .as_deref()
        .and_then(crate::ordnerschritte::ohne_vorsatz)
        .map(str::to_owned)
        .ok_or(Loeschfehler::Intern(Stelle::Endpfad))?;
    let schluessel = sys
        .schluessel(&griff)
        .filter(|s| schluessel_form(s))
        .ok_or(Loeschfehler::Intern(Stelle::Schluessel))?;
    Ok((
        Ordner {
            _griff: griff,
            endpfad,
        },
        schluessel,
    ))
}

/// The whole program after the name: [`aufruf`], the checks of the folder (first form), the container, `projekt_loeschen`, and
/// only on `{"ok":true}` the grants (first form), the window grant and the profile. The first fault ends the program; what
/// stands then stays, and a second call takes it out (repeatable).
///
/// The order of the removal and what a fault leaves: the grants come first, in the first form the working folder and then the
/// certificate stores in one call (`winsys::freigaben_entfernen` works the stores also when the folders fail, and the first error
/// is the result), in the second form the stores alone. A fault there ends with 70 `stelle=freigaben` before the window grant
/// and the profile: the profile, and with it the SID, stays, so a second call forms the same container and takes the rest out.
/// The profile goes last, only after every grant is out.
///
/// # Errors
/// The [`Loeschfehler`] of the first fault.
pub fn loeschen<S: LoeschSystem>(sys: &S, args: &[OsString]) -> Result<(), Loeschfehler> {
    let (ordner, schluessel) = match aufruf(args)? {
        Ziel::Ordner(pfad) => {
            let (o, s) = ordner_pruefen(sys, &pfad)?;
            (Some(o), s)
        }
        Ziel::Schluessel(s) => (None, s),
    };
    let container = sys
        .container(&schluessel)
        .ok_or(Loeschfehler::Intern(Stelle::Container))?;
    let mut steuer = sys.steuer_oeffnen().ok_or(Loeschfehler::DienstFehlt)?;
    let antwort = steuer
        .anfrage(zeile(&schluessel).as_bytes())
        .ok_or(Loeschfehler::DienstFehlt)?;
    urteil(&antwort)?;
    let freigaben_weg = match &ordner {
        // both also when the first fails, as the stores inside the first
        Some(o) => {
            let ordner = sys.freigaben_entfernen(&container.sid, &o.endpfad);
            sys.objekte_entziehen(&container.sid, &o.endpfad) && ordner
        }
        None => sys.speicher_entfernen(&container.sid),
    };
    if !freigaben_weg {
        return Err(Loeschfehler::Intern(Stelle::Freigaben));
    }
    if !sys.fenster_entfernen(&container.sid) {
        return Err(Loeschfehler::Intern(Stelle::Fenster));
    }
    if !sys.profil_loeschen(&container.name) {
        return Err(Loeschfehler::Intern(Stelle::Profil));
    }
    drop(ordner);
    Ok(())
}

/// [`loeschen`] with every panic caught: a panic ends as 70 `loeschen.intern` with [`Stelle::Panik`] instead of the exit code 101
/// of the runtime (contract windows-einschluss, section "Programm `einschluss-loeschen`", addendum "Panik und Reihenfolge des
/// Rückbaus"). A deleting program never ends with a panic; every unexpected state is a code of the table with its line.
///
/// This hides no error: [`loeschen`] reports every known fault with its own place, and the panic stays visible as its own word
/// and as the line of [`panik_zeile`] that the hook of the program writes before the unwind. What stood at the panic stays, as
/// after every other 70; a second call takes it out (repeatable). It needs the unwind of the release profile; with
/// `panic = "abort"` the program would end with the code of the abort, never with 0.
///
/// # Errors
/// As [`loeschen`]; 70 with [`Stelle::Panik`] for a panic.
pub fn loeschen_gefangen<S: LoeschSystem>(sys: &S, args: &[OsString]) -> Result<(), Loeschfehler> {
    // `AssertUnwindSafe`: after a panic nothing of `sys` or `args` is used again; the program ends with the error.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| loeschen(sys, args)))
        .unwrap_or(Err(Loeschfehler::Intern(Stelle::Panik)))
}

/// The line the panic hook of `einschluss-loeschen` writes to stderr: `loeschen.panik: ort=<file>:<line>` with LF, only the last
/// part of the source file and the line, or `ort=unbekannt` without a place. The message of the panic is left out: it may hold
/// data (an index, a text of the system); the file of a crate from the registry would name the folders of the build machine.
#[must_use]
pub fn panik_zeile(ort: Option<(&str, u32)>) -> String {
    match ort {
        Some((datei, zeile)) => {
            let name = datei.rsplit(['/', '\\']).next().unwrap_or(datei);
            format!("loeschen.panik: ort={name}:{zeile}\n")
        }
        None => "loeschen.panik: ort=unbekannt\n".to_owned(),
    }
}

#[cfg(test)]
mod tests;

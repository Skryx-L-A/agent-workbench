//! `wb halter einrichten <konto>` (contract `rust/spec/paket`, section "Halter einrichten"; decision of the orchestrator,
//! 15.12.2026): an administrator enters one person into `%ProgramData%\agent-workbench\halter\halter.json` and starts the holder
//! and the service part of mode 2 again.
//!
//! The call takes the account and nothing else. The targets with their paths come from the template `vorlage\lauf\vorgabe.json` of
//! the installation, the same file from which the run folder of a person gets its `vorgabe.json`, so both always name the same paths;
//! the one role is fixed ([`BRUECKE`]). Accounts that are entered already stay, with their pseudonym, and so do `server` and `kids`.
//!
//! The file is replaced in one step and only when it carries exactly the owner and the list of the setup
//! (`winsys::verwaltet_lesen_genau`, `winsys::verwaltet_ersetzen`), and only with bytes that the reader of the holder takes
//! ([`annehmbar`]).
//!
//! The module has its own ends ([`Ende`]) and its own part of the machine ([`Rechner`]); what it shares with `wb laufordner anlegen`
//! (the elevation, the account, the folders, the template) goes through [`System`].

use std::path::Path;
use std::time::Duration;

use serde_json::{Map, Value, json};
use winsys::{Dienstzustand, Sid};

use super::laufdateien::{DATEI_MAX, verwaltung_urteil, vorlage_pfad};
use super::{System, laufordner};
use crate::bewerte::{Ergebnis, Strom};

/// The service of the holder.
pub const HALTER_DIENST: &str = "wb-halter";

/// The value of the role `bruecke`: the virtual account of the service part of mode 2 (holder contract, section 2.2a).
pub const BRUECKE: &str = "NT SERVICE\\wb-modellweg";

/// The largest `halter.json` that is read: the limit of the reader of the holder (`halter::konfig::GROESSE_MAX`).
pub const GROESSE_MAX: u64 = 1 << 20;

/// Most accounts of `halter.json` under Windows (`halter::konfig::KONTEN_MAX_WINDOWS`).
pub const KONTEN_MAX: usize = 62;

/// The pause between two looks at a service.
pub const PAUSE: Duration = Duration::from_millis(250);

/// How often a service is looked at for one change of its state: with [`PAUSE`] about 30 seconds. A stop of the holder gives open
/// calls at most 8 seconds.
pub const BLICKE: u32 = 120;

/// The line on success when the person is new in the file.
pub const EINGERICHTET: &str =
    "wb.halter_eingerichtet: Die Person ist im Halter eingetragen; beide Dienste laufen.";

/// The line on success when the person was entered already.
pub const BESTAND: &str =
    "wb.halter_bestand: Die Person war im Halter schon eingetragen; beide Dienste laufen.";

/// The line before the other one when targets or roles of a file with accounts were not those of the package.
pub const ERSETZT: &str = "wb.halter_vorgabe_ersetzt: Ziele oder Rollen wichen von der Vorgabe des Pakets ab und sind ersetzt.";

/// How a call ends when it does not succeed: one fixed line on stderr and a fixed exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ende {
    /// An end that `wb` already has (call, elevation, account, folders, template).
    Wb(super::Ende),
    /// `halter.json` or its folder is missing (exit 69).
    DateiFehlt,
    /// `halter.json` or its folder has another owner or another list than the setup gives, or is redirected (exit 69).
    DateiUnsicher,
    /// `halter.json` is larger than the limit, or the reader of the holder does not take it (exit 69).
    DateiForm,
    /// The file changed between the reading and the writing, or another call holds it (exit 69).
    DateiBelegt,
    /// The file holds [`KONTEN_MAX`] accounts already (exit 69).
    Voll,
    /// `wb-halter` does not stop or does not run again (exit 69).
    DienstHalter,
    /// `wb-modellweg` does not stop or does not run again (exit 69).
    DienstModellweg,
}

impl From<super::Ende> for Ende {
    fn from(e: super::Ende) -> Self {
        Ende::Wb(e)
    }
}

impl Ende {
    /// The exit code.
    #[must_use]
    pub fn rc(self) -> u8 {
        match self {
            Ende::Wb(e) => e.rc(),
            _ => 69,
        }
    }

    /// The fixed line (ASCII, no path, no SID, no name of an account).
    #[must_use]
    pub fn zeile(self) -> String {
        match self {
            Ende::Wb(e) => return e.zeile(),
            Ende::DateiFehlt => {
                "wb.halterdatei_fehlt: Die Datei halter.json fehlt; MSI reparieren. Nichts ist geschrieben."
            }
            Ende::DateiUnsicher => {
                "wb.halterdatei_unsicher: Besitzer oder Liste von halter.json oder ihrem Ordner weichen ab; MSI reparieren. Nichts ist geschrieben."
            }
            Ende::DateiForm => {
                "wb.halterdatei_form: Die bestehende halter.json hat eine falsche Form. Nichts ist geschrieben."
            }
            Ende::DateiBelegt => {
                "wb.halterdatei_belegt: Die halter.json wird gerade geaendert; den Befehl wiederholen. Nichts ist geschrieben."
            }
            Ende::Voll => {
                "wb.halter_voll: Im Halter stehen schon 62 Konten, mehr nimmt er nicht. Nichts ist geschrieben."
            }
            Ende::DienstHalter => {
                "wb.dienst_halter: Die halter.json steht, aber wb-halter haelt nicht an oder laeuft nicht wieder; den Befehl wiederholen."
            }
            Ende::DienstModellweg => {
                "wb.dienst_modellweg: Die halter.json steht, aber wb-modellweg haelt nicht an oder laeuft nicht wieder; den Befehl wiederholen."
            }
        }
        .to_owned()
    }

    /// The result of this end: the line on stderr with the exit code.
    #[must_use]
    pub fn ergebnis(self) -> Ergebnis {
        Ergebnis {
            rc: self.rc(),
            strom: Strom::Stderr,
            zeilen: vec![self.zeile()],
        }
    }
}

/// What only this subcommand reads from or changes on the machine. [`Echt`] is the real form; the tests use their own.
pub trait Rechner {
    /// The bytes of `halter.json`, only with exactly the owner and the list of the setup.
    ///
    /// # Errors
    /// The ends of [`datei_fehler`].
    fn lesen(&self, pfad: &str) -> Result<Vec<u8>, Ende>;
    /// Replaces the bytes `alt` of the file by `neu` in one step, with the same owner and list.
    ///
    /// # Errors
    /// [`Ende::DateiBelegt`] when the file no longer holds `alt`; the ends of [`datei_fehler`]. Nothing is changed then.
    fn ersetzen(&self, pfad: &str, alt: &[u8], neu: &[u8]) -> Result<(), Ende>;
    /// The state of the service `name`.
    ///
    /// # Errors
    /// The error of `winsys`.
    fn zustand(&self, name: &str) -> Result<Dienstzustand, winsys::Fehler>;
    /// Asks the service `name` to stop.
    ///
    /// # Errors
    /// The error of `winsys`.
    fn anhalten(&self, name: &str) -> Result<(), winsys::Fehler>;
    /// Starts the service `name`.
    ///
    /// # Errors
    /// The error of `winsys`.
    fn starten(&self, name: &str) -> Result<(), winsys::Fehler>;
    /// Waits for [`PAUSE`].
    fn warten(&self);
}

/// The real machine, through `winsys` only. Outside Windows every call of `winsys` fails (fail closed).
#[derive(Debug, Clone, Copy, Default)]
pub struct Echt;

/// The two readers of `halter.json`, in the order of the setup: the holder and the service part of mode 2.
#[must_use]
pub fn leser() -> [Sid; 2] {
    [
        winsys::dienst_sid(HALTER_DIENST),
        winsys::dienst_sid(winsys::MODELLWEG_DIENST),
    ]
}

impl Rechner for Echt {
    fn lesen(&self, pfad: &str) -> Result<Vec<u8>, Ende> {
        winsys::verwaltet_lesen_genau(Path::new(pfad), &leser(), GROESSE_MAX).map_err(datei_fehler)
    }

    fn ersetzen(&self, pfad: &str, alt: &[u8], neu: &[u8]) -> Result<(), Ende> {
        match winsys::verwaltet_ersetzen(Path::new(pfad), &leser(), alt, neu) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Ende::DateiBelegt),
            Err(f) => Err(datei_fehler(f)),
        }
    }

    fn zustand(&self, name: &str) -> Result<Dienstzustand, winsys::Fehler> {
        winsys::dienst_zustand(name)
    }

    fn anhalten(&self, name: &str) -> Result<(), winsys::Fehler> {
        winsys::dienst_anhalten(name)
    }

    fn starten(&self, name: &str) -> Result<(), winsys::Fehler> {
        winsys::dienst_starten(name)
    }

    fn warten(&self) {
        std::thread::sleep(PAUSE);
    }
}

/// `ERROR_SHARING_VIOLATION`: another call holds the file or the new one next to it.
const GETEILT: i32 = 32;

/// The end of an error of `winsys::verwaltet_lesen_genau` and `winsys::verwaltet_ersetzen`.
#[must_use]
pub fn datei_fehler(f: winsys::Fehler) -> Ende {
    match f {
        winsys::Fehler::Fehlt => Ende::DateiFehlt,
        winsys::Fehler::Umgelenkt
        | winsys::Fehler::Art
        | winsys::Fehler::Fremd
        | winsys::Fehler::Offen => Ende::DateiUnsicher,
        winsys::Fehler::ZuLang => Ende::DateiForm,
        winsys::Fehler::Os(GETEILT) => Ende::DateiBelegt,
        winsys::Fehler::Volume => Ende::Wb(super::Ende::OrtFremd),
        _ => Ende::Wb(super::Ende::System),
    }
}

/// Whether the reader of the holder takes `bytes` as `halter.json` under Windows (`halter::konfig::lesen_als`, the function of its
/// start). Outside Windows the program has no such reader and refuses (fail closed); the tests have it on every system.
#[must_use]
pub fn annehmbar(bytes: &[u8]) -> bool {
    #[cfg(any(windows, test))]
    let gut = halter::konfig::lesen_als(bytes, halter::konfig::Plattform::Windows).is_ok();
    #[cfg(not(any(windows, test)))]
    let gut = {
        let _ = bytes;
        false
    };
    gut
}

/// The path of `halter.json` below the level `<ProgramData>\agent-workbench`.
fn datei_pfad(ebene: &str) -> String {
    format!("{ebene}\\halter\\halter.json")
}

/// The targets of `halter.json` from the template `vorgabe.json` of the installation: one target for each net target with
/// `schluessel` true of a route of the kind `cloud`, named by its host. It is the rule of `postinst` under Linux (contract
/// `rust/spec/paket`, section "halter.json"), but closed: a net target that gives no valid target ends the call, it is not left
/// out, because the template belongs to the package. No host and no path stands here, so the switch of the first start
/// `erststart_antwortform`, a diagnosis whose hosts `postinst` names itself, is not written.
///
/// # Errors
/// [`super::Ende::VorlageForm`] for every fault of the form, two targets of one host, a switch `eingeschraenktes_token` that is no
/// truth value (never a fall back to the token of the device login), and a template without any target.
pub fn ziele(vorlage: &[u8]) -> Result<Map<String, Value>, super::Ende> {
    ziele_aus(vorlage)
        .filter(|z| !z.is_empty())
        .ok_or(super::Ende::VorlageForm)
}

/// The steps of [`ziele`]; `None` for a fault of the form.
fn ziele_aus(vorlage: &[u8]) -> Option<Map<String, Value>> {
    if vorlage.len() > DATEI_MAX {
        return None;
    }
    let wert = crate::ohne_doppel::lesen(vorlage).ok()?;
    let mut ziele = Map::new();
    for route in wert.get("routen")?.as_array()? {
        if route.get("art")?.as_str()? != "cloud" {
            continue;
        }
        let endung = match route.get("eingeschraenktes_token") {
            None | Some(Value::Bool(false)) => "",
            Some(Value::Bool(true)) => ".eingeschraenkt",
            Some(_) => return None,
        };
        let geheimnis = format!("anmeldung.{}{endung}", route.get("schluessel")?.as_str()?);
        for nz in route.get("netzziele")?.as_array()? {
            if !nz.get("schluessel")?.as_bool()? {
                continue;
            }
            let host = nz.get("host")?.as_str()?;
            let mut pfade = Vec::new();
            for regel in nz.get("pfade")?.as_array()? {
                let methode = regel.get("methode")?.as_str()?;
                let pfad = regel.get("pfad")?.as_str()?;
                if matches!(methode, "GET" | "POST") {
                    pfade.push(format!("{methode} {pfad}"));
                }
            }
            let ziel = json!({
                "host": host,
                "port": nz.get("port")?,
                "tls": true,
                "praefix": "",
                "kopf": "authorization",
                "vorsatz": "Bearer ",
                "schluessel": geheimnis,
                "pfade": pfade,
            });
            if pfade.is_empty() || ziele.insert(host.to_owned(), ziel).is_some() {
                return None;
            }
        }
    }
    Some(ziele)
}

/// What [`eintragen`] makes of the existing file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neu {
    /// The new bytes, `None` when the file says the same already.
    pub bytes: Option<Vec<u8>>,
    /// Whether the person was not entered before.
    pub person_neu: bool,
    /// Whether targets or roles of a file with accounts were others than those of the package.
    pub ersetzt: bool,
}

/// Enters `person` into the bytes `alt` of `halter.json`, with the targets `ziele`. The accounts, `server` and `kids` stay; the
/// person gets `{"person":null}` unless it is entered already; `rollen` and `ziele` are exactly those of the package.
///
/// # Errors
/// [`Ende::DateiForm`] when the reader of the holder does not take `alt`; [`Ende::Voll`] for one account more than [`KONTEN_MAX`];
/// [`super::Ende::VorlageForm`] when it does not take the new bytes.
pub fn eintragen(alt: &[u8], person: &Sid, ziele: Map<String, Value>) -> Result<Neu, Ende> {
    if !annehmbar(alt) {
        return Err(Ende::DateiForm);
    }
    let vorher = crate::ohne_doppel::lesen(alt).map_err(|_| Ende::DateiForm)?;
    let mut wert = vorher.clone();
    let konten = wert
        .get_mut("konten")
        .and_then(Value::as_object_mut)
        .ok_or(Ende::DateiForm)?;
    let eingerichtet = !konten.is_empty();
    let person_neu = !konten.contains_key(&person.text());
    if person_neu {
        if konten.len() >= KONTEN_MAX {
            return Err(Ende::Voll);
        }
        konten.insert(person.text(), json!({ "person": null }));
    }
    wert["rollen"] = json!({ "bruecke": BRUECKE });
    wert["ziele"] = Value::Object(ziele);
    let ersetzt =
        eingerichtet && (wert["rollen"] != vorher["rollen"] || wert["ziele"] != vorher["ziele"]);
    if wert == vorher {
        return Ok(Neu {
            bytes: None,
            person_neu,
            ersetzt,
        });
    }
    let mut text =
        formate::kette::kanonisch(&wert).map_err(|_| Ende::Wb(super::Ende::VorlageForm))?;
    text.push('\n');
    let bytes = text.into_bytes();
    if !annehmbar(&bytes) {
        return Err(Ende::Wb(super::Ende::VorlageForm));
    }
    Ok(Neu {
        bytes: Some(bytes),
        person_neu,
        ersetzt,
    })
}

/// Stops the service `name` and waits until it stands: at most [`BLICKE`] looks. A service between two states is waited for; one that
/// runs is asked once.
fn anhalten(name: &str, rechner: &impl Rechner) -> bool {
    let mut gebeten = false;
    for _ in 0..BLICKE {
        match rechner.zustand(name) {
            Ok(Dienstzustand::Gestoppt) => return true,
            Ok(Dienstzustand::Laeuft) if !gebeten => {
                if rechner.anhalten(name).is_err() {
                    return false;
                }
                gebeten = true;
            }
            Ok(_) => {}
            Err(_) => return false,
        }
        rechner.warten();
    }
    false
}

/// Starts the service `name` and waits until it runs: at most [`BLICKE`] looks. A service that stands again after its start has
/// ended with an error; the call does not wait any longer then.
fn starten(name: &str, rechner: &impl Rechner) -> bool {
    if rechner.starten(name).is_err() {
        return false;
    }
    for _ in 0..BLICKE {
        match rechner.zustand(name) {
            Ok(Dienstzustand::Laeuft) => return true,
            Ok(Dienstzustand::Uebergang) => rechner.warten(),
            Ok(Dienstzustand::Gestoppt) | Err(_) => return false,
        }
    }
    false
}

/// Both services again, in the order of their dependency: `wb-modellweg` hangs on `wb-halter` and needs its pipe at the start.
fn neu_starten(rechner: &impl Rechner) -> Result<(), Ende> {
    let modellweg = winsys::MODELLWEG_DIENST;
    for (name, tun, ende) in [
        (modellweg, false, Ende::DienstModellweg),
        (HALTER_DIENST, false, Ende::DienstHalter),
        (HALTER_DIENST, true, Ende::DienstHalter),
        (modellweg, true, Ende::DienstModellweg),
    ] {
        let gut = if tun {
            starten(name, rechner)
        } else {
            anhalten(name, rechner)
        };
        if !gut {
            return Err(ende);
        }
    }
    Ok(())
}

/// The whole subcommand for the argument `konto`; on success its lines. Order, each step ends the call with its code: the form of
/// the argument, the elevation, the SID of the person, the level `%ProgramData%\agent-workbench`, the template of the installation
/// with its list, the existing file, the new bytes, the replacing, the two services. The services are started again also when the
/// file stays as it is, so a second call heals a start that failed.
///
/// # Errors
/// The ends of each step.
pub fn einrichten(
    konto: &str,
    system: &impl System,
    rechner: &impl Rechner,
) -> Result<Vec<String>, Ende> {
    if !laufordner::ist_sid_text(konto) && !laufordner::konto_form(konto) {
        return Err(Ende::Wb(super::Ende::Aufruf));
    }
    if !system.erhoeht()? {
        return Err(Ende::Wb(super::Ende::NichtErhoeht));
    }
    let person = laufordner::person(konto, system)?;
    let ebene =
        laufordner::ebene(&system.programmdaten()?).ok_or(Ende::Wb(super::Ende::OrtFremd))?;
    system.ebene_pruefen(&ebene)?;
    let (vorlage, liste) =
        system.vorlage_lesen(&vorlage_pfad(&system.installation()?, "vorgabe.json"))?;
    if !verwaltung_urteil(&liste) {
        return Err(Ende::Wb(super::Ende::VorlageUnsicher));
    }
    let ziele = ziele(&vorlage)?;
    let pfad = datei_pfad(&ebene);
    let alt = rechner.lesen(&pfad)?;
    let neu = eintragen(&alt, &person, ziele)?;
    if let Some(bytes) = &neu.bytes {
        rechner.ersetzen(&pfad, &alt, bytes)?;
    }
    neu_starten(rechner)?;
    let ersetzt = neu.ersetzt.then(|| ERSETZT.to_owned());
    let ende = if neu.person_neu {
        EINGERICHTET
    } else {
        BESTAND
    };
    Ok(ersetzt.into_iter().chain([ende.to_owned()]).collect())
}

/// [`einrichten`] as the result of the program.
#[must_use]
pub fn aufruf(konto: &str, system: &impl System, rechner: &impl Rechner) -> Ergebnis {
    match einrichten(konto, system, rechner) {
        Ok(zeilen) => Ergebnis {
            rc: 0,
            strom: Strom::Stdout,
            zeilen,
        },
        Err(e) => e.ergebnis(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    use super::super::probe::{INSTALLATION, Probe, verwaltet};
    use super::*;

    /// The template of the package, the bytes that the MSI installs.
    const VORGABE: &str = include_str!("../../../../paket/windows-x64/vorgabe-vorlage.json");
    /// The start form that the setup writes (holder contract, section 2.2a).
    const STARTFORM: &str =
        r#"{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}"#;
    const PERSON: &str = "S-1-5-21-1-2-3-1001";
    const ANDERE: &str = "S-1-5-21-1-2-3-1002";
    const PFAD: &str = "C:\\ProgramData\\agent-workbench\\halter\\halter.json";
    const MODELLWEG: &str = winsys::MODELLWEG_DIENST;

    /// A change of the machine of `wb` before a call.
    type Aendern = fn(&mut Probe);

    /// The services and the file of the tests. A service answers with its queue of states first, then with its state.
    struct Maschine {
        datei: RefCell<Result<Vec<u8>, Ende>>,
        ersetzen: Result<(), Ende>,
        /// Every change of the machine, in order.
        ablauf: RefCell<Vec<String>>,
        stand: RefCell<[(&'static str, Dienstzustand); 2]>,
        /// The states that the next looks at any service give, before its own state.
        folge: RefCell<VecDeque<Result<Dienstzustand, winsys::Fehler>>>,
        /// The call (`halt <name>` or `start <name>`) that fails.
        scheitert: Option<String>,
        /// The call that changes nothing: the service stays in the state of the second part.
        haengt: Option<(String, Dienstzustand)>,
        pausen: Cell<u32>,
    }

    impl Maschine {
        fn mit(datei: &str) -> Self {
            Maschine {
                datei: RefCell::new(Ok(datei.as_bytes().to_vec())),
                ersetzen: Ok(()),
                ablauf: RefCell::new(Vec::new()),
                stand: RefCell::new([
                    (HALTER_DIENST, Dienstzustand::Laeuft),
                    (MODELLWEG, Dienstzustand::Laeuft),
                ]),
                folge: RefCell::new(VecDeque::new()),
                scheitert: None,
                haengt: None,
                pausen: Cell::new(0),
            }
        }

        fn schalten(
            &self,
            was: &str,
            name: &str,
            ziel: Dienstzustand,
        ) -> Result<(), winsys::Fehler> {
            let schritt = format!("{was} {name}");
            self.ablauf.borrow_mut().push(schritt.clone());
            if self.scheitert.as_ref() == Some(&schritt) {
                return Err(winsys::Fehler::Os(5));
            }
            let ziel = match &self.haengt {
                Some((s, z)) if *s == schritt => *z,
                _ => ziel,
            };
            for (n, z) in self.stand.borrow_mut().iter_mut() {
                if *n == name {
                    *z = ziel;
                }
            }
            Ok(())
        }

        fn text(&self) -> String {
            String::from_utf8(self.datei.borrow().clone().expect("file")).expect("utf-8")
        }

        fn wert(&self) -> Value {
            serde_json::from_str(&self.text()).expect("json")
        }
    }

    impl Rechner for Maschine {
        fn lesen(&self, pfad: &str) -> Result<Vec<u8>, Ende> {
            assert_eq!(pfad, PFAD);
            self.datei.borrow().clone()
        }
        fn ersetzen(&self, pfad: &str, alt: &[u8], neu: &[u8]) -> Result<(), Ende> {
            assert_eq!(pfad, PFAD);
            assert_eq!(self.datei.borrow().as_deref(), Ok(alt));
            self.ersetzen?;
            self.ablauf.borrow_mut().push("ersetzen".to_owned());
            *self.datei.borrow_mut() = Ok(neu.to_vec());
            Ok(())
        }
        fn zustand(&self, name: &str) -> Result<Dienstzustand, winsys::Fehler> {
            if let Some(z) = self.folge.borrow_mut().pop_front() {
                return z;
            }
            let stand = self.stand.borrow();
            let (_, z) = stand.iter().find(|(n, _)| *n == name).expect("service");
            Ok(*z)
        }
        fn anhalten(&self, name: &str) -> Result<(), winsys::Fehler> {
            self.schalten("halt", name, Dienstzustand::Gestoppt)
        }
        fn starten(&self, name: &str) -> Result<(), winsys::Fehler> {
            self.schalten("start", name, Dienstzustand::Laeuft)
        }
        fn warten(&self) {
            self.pausen.set(self.pausen.get() + 1);
        }
    }

    const NEUSTART: [&str; 4] = [
        "halt wb-modellweg",
        "halt wb-halter",
        "start wb-halter",
        "start wb-modellweg",
    ];

    /// The machine of `wb` with the real template of the package.
    fn probe() -> Probe {
        let mut s = Probe::gut();
        vorlage(&mut s, VORGABE);
        s
    }

    fn vorlage(s: &mut Probe, text: &str) {
        s.vorlagen = vec![(
            format!("{INSTALLATION}\\vorlage\\lauf\\vorgabe.json"),
            Ok((text.as_bytes().to_vec(), verwaltet())),
        )];
    }

    /// The call ends with `ende`, writes nothing and touches no service.
    fn nichts_getan(konto: &str, s: &Probe, m: &Maschine, ende: Ende) {
        let vorher = m.datei.borrow().clone();
        assert_eq!(einrichten(konto, s, m), Err(ende));
        assert_eq!(*m.datei.borrow(), vorher, "{ende:?}");
        assert!(m.ablauf.borrow().is_empty(), "{ende:?}");
    }

    #[test]
    fn the_first_person_is_entered_and_both_services_run_again() {
        let m = Maschine::mit(STARTFORM);
        let e = aufruf("beispiel", &probe(), &m);
        assert_eq!((e.rc, e.strom), (0, Strom::Stdout));
        assert_eq!(e.zeilen, vec![EINGERICHTET.to_owned()]);
        assert_eq!(m.ablauf.borrow()[0], "ersetzen");
        assert_eq!(m.ablauf.borrow()[1..], NEUSTART);
        let w = m.wert();
        assert_eq!(w["konten"], json!({ PERSON: { "person": null } }));
        assert_eq!(
            w["rollen"],
            json!({ "bruecke": "NT SERVICE\\wb-modellweg" })
        );
        assert_eq!((&w["server"], &w["kids"]), (&json!({}), &json!({})));
        assert!(annehmbar(m.text().as_bytes()));
        // counter-check: the reader of the holder is asked, a file with one more key is refused
        let mehr = m.text().replacen('{', "{\"x\":1,", 1);
        assert!(!annehmbar(mehr.as_bytes()));
    }

    /// The targets say what the template of the package says, host by host and path by path, read here a second time; nothing else.
    /// Counter-check: a path added to the template arrives in the target, and a net target without a key gives none.
    #[test]
    fn the_targets_are_those_of_the_template() {
        let mehr = VORGABE.replacen(
            "\"pfade\": [",
            "\"pfade\": [{\"methode\": \"GET\", \"pfad\": \"/neu\"},",
            1,
        );
        assert_ne!(mehr, VORGABE);
        for text in [VORGABE, &mehr] {
            let vorlage: Value = serde_json::from_str(text).expect("json");
            let route = &vorlage["routen"][0];
            assert_eq!(route["schluessel"], "copilot");
            let alle = route["netzziele"].as_array().expect("net targets");
            let mit: Vec<&Value> = alle.iter().filter(|n| n["schluessel"] == true).collect();
            assert!(!mit.is_empty() && mit.len() < alle.len());
            let z = ziele(text.as_bytes()).expect("targets");
            assert_eq!(z.len(), mit.len());
            for n in mit {
                let pfade: Vec<String> = n["pfade"]
                    .as_array()
                    .expect("paths")
                    .iter()
                    .map(|p| {
                        [&p["methode"], &p["pfad"]]
                            .map(|t| t.as_str().expect("text"))
                            .join(" ")
                    })
                    .collect();
                assert_eq!(
                    z[n["host"].as_str().expect("host")],
                    json!({
                        "host": n["host"], "port": n["port"], "tls": true, "praefix": "", "kopf": "authorization",
                        "vorsatz": "Bearer ", "schluessel": "anmeldung.copilot", "pfade": pfade,
                    })
                );
            }
            assert_eq!(
                text.contains("/neu"),
                z.values().any(|z| z["pfade"][0] == "GET /neu")
            );
        }
    }

    #[test]
    fn the_restricted_token_never_falls_back() {
        let mit = |schalter: &str| {
            VORGABE.replacen(
                "\"art\": \"cloud\",",
                &format!("\"art\": \"cloud\", \"eingeschraenktes_token\": {schalter},"),
                1,
            )
        };
        for (schalter, name) in [
            ("true", "anmeldung.copilot.eingeschraenkt"),
            ("false", "anmeldung.copilot"),
        ] {
            let z = ziele(mit(schalter).as_bytes()).expect("targets");
            assert!(z.values().all(|z| z["schluessel"] == *name), "{schalter}");
        }
        for schalter in ["\"true\"", "1", "null"] {
            assert_eq!(
                ziele(mit(schalter).as_bytes()),
                Err(super::super::Ende::VorlageForm),
                "{schalter}"
            );
        }
    }

    #[test]
    fn a_template_without_a_valid_target_writes_nothing() {
        let form = Ende::Wb(super::super::Ende::VorlageForm);
        let zu_lang = format!("{VORGABE}{}", " ".repeat(DATEI_MAX));
        for text in [
            "",
            "[]",
            "{\"fassung\": 2}",
            "{\"routen\": []}",
            "{\"routen\": [], \"routen\": []}",
            // the same host twice, a target without a path, a host and a port that the reader of the holder refuses
            &VORGABE.replace("api.github.com", "api.githubcopilot.com"),
            &VORGABE.replace("\"GET\"", "\"PUT\""),
            &VORGABE.replace("api.github.com", "API github"),
            &VORGABE.replace("443", "0"),
            &zu_lang,
        ] {
            let mut s = probe();
            vorlage(&mut s, text);
            nichts_getan(PERSON, &s, &Maschine::mit(STARTFORM), form);
        }
    }

    #[test]
    fn a_second_person_joins_and_everything_else_stays() {
        let m = Maschine::mit(STARTFORM);
        assert!(einrichten(PERSON, &probe(), &m).is_ok());
        let pseudonym = format!("ps_{}", "a".repeat(32));
        let server = json!({"x": {"host": "mcp.example.invalid", "port": 443, "tls": true, "pfad": "/mcp",
            "kopf": "authorization", "vorsatz": "Bearer ", "schluessel": "mcp.x", "freigabe": true,
            "werkzeuge": {"a": "lesend"}, "lokal": false}});
        let mut w = m.wert();
        w["konten"][PERSON]["person"] = json!(pseudonym);
        w["server"] = server.clone();
        *m.datei.borrow_mut() = Ok(w.to_string().into_bytes());
        assert_eq!(
            einrichten(ANDERE, &probe(), &m),
            Ok(vec![EINGERICHTET.to_owned()])
        );
        let w = m.wert();
        assert_eq!(
            w["konten"],
            json!({ PERSON: { "person": pseudonym }, ANDERE: { "person": null } })
        );
        assert_eq!(w["server"], server);
    }

    /// The same person again: the same bytes, also in another spelling of the file; the services start again all the same.
    #[test]
    fn the_same_person_again_changes_no_byte() {
        let m = Maschine::mit(STARTFORM);
        assert!(einrichten(PERSON, &probe(), &m).is_ok());
        let huebsch = serde_json::to_string_pretty(&m.wert()).expect("json");
        for text in [m.text(), huebsch] {
            *m.datei.borrow_mut() = Ok(text.clone().into_bytes());
            m.ablauf.borrow_mut().clear();
            assert_eq!(
                einrichten(PERSON, &probe(), &m),
                Ok(vec![BESTAND.to_owned()])
            );
            assert_eq!(m.text(), text);
            assert_eq!(*m.ablauf.borrow(), NEUSTART);
        }
    }

    #[test]
    fn other_targets_or_roles_are_replaced_and_named() {
        let m = Maschine::mit(STARTFORM);
        assert!(einrichten(PERSON, &probe(), &m).is_ok());
        let soll = m.text();
        let weit = soll.replacen("\"pfade\":[", "\"pfade\":[\"GET /*\",", 1);
        let hub = soll.replace(
            "\"rollen\":{",
            "\"rollen\":{\"hub\":\"NT SERVICE\\\\wb-hub\",",
        );
        for text in [weit, hub] {
            assert_ne!(text, soll);
            *m.datei.borrow_mut() = Ok(text.into_bytes());
            assert_eq!(
                einrichten(PERSON, &probe(), &m),
                Ok(vec![ERSETZT.to_owned(), BESTAND.to_owned()])
            );
            assert_eq!(m.text(), soll);
        }
    }

    #[test]
    fn the_sixty_third_account_is_refused() {
        let voll = |n: usize| {
            let m = Maschine::mit(STARTFORM);
            assert!(einrichten(PERSON, &probe(), &m).is_ok());
            let mut w = m.wert();
            for i in 1..n {
                w["konten"][format!("S-1-5-21-1-2-3-{}", 2000 + i)] = json!({ "person": null });
            }
            Maschine::mit(&w.to_string())
        };
        nichts_getan(ANDERE, &probe(), &voll(62), Ende::Voll);
        // counter-checks: the 62nd is taken, and a person of a full file is no new one
        assert!(einrichten(ANDERE, &probe(), &voll(61)).is_ok());
        assert_eq!(
            einrichten(PERSON, &probe(), &voll(62)),
            Ok(vec![BESTAND.to_owned()])
        );
        assert_eq!(KONTEN_MAX, halter::konfig::KONTEN_MAX_WINDOWS);
        assert_eq!(GROESSE_MAX, halter::konfig::GROESSE_MAX as u64);
    }

    #[test]
    fn an_existing_file_that_is_not_as_expected_is_never_written() {
        for text in [
            "",
            "{}",
            &STARTFORM.replace(":1", ":2"),
            &STARTFORM.replace("\"kids\":{}", "\"kids\":{},\"kids\":{}"),
            &STARTFORM.replace("\"konten\":{}", "\"konten\":{\"1000\":{\"person\":null}}"),
        ] {
            nichts_getan(PERSON, &probe(), &Maschine::mit(text), Ende::DateiForm);
        }
        for e in [Ende::DateiFehlt, Ende::DateiUnsicher, Ende::DateiBelegt] {
            let m = Maschine::mit(STARTFORM);
            *m.datei.borrow_mut() = Err(e);
            nichts_getan(PERSON, &probe(), &m, e);
            let mut m = Maschine::mit(STARTFORM);
            m.ersetzen = Err(e);
            nichts_getan(PERSON, &probe(), &m, e);
        }
    }

    #[test]
    fn every_step_before_the_file_ends_the_call() {
        use super::super::Ende as W;
        let faelle: [(&str, Aendern, W); 9] = [
            ("a\u{7}", |s| s.erhoeht = Ok(false), W::Aufruf),
            (PERSON, |s| s.erhoeht = Ok(false), W::NichtErhoeht),
            (PERSON, |s| s.erhoeht = Err(W::System), W::System),
            (
                "wer",
                |s| s.konto = Err(W::KontoUnbekannt),
                W::KontoUnbekannt,
            ),
            ("S-1-5-32-544", |_| (), W::KeinePerson),
            (
                PERSON,
                |s| s.sid = Err(W::KontoNichtPruefbar),
                W::KontoNichtPruefbar,
            ),
            (
                PERSON,
                |s| s.programmdaten = Ok("ProgramData".to_owned()),
                W::OrtFremd,
            ),
            (
                PERSON,
                |s| s.ebene = Err(W::PaketordnerUnsicher),
                W::PaketordnerUnsicher,
            ),
            (
                PERSON,
                |s| s.installation = Err(W::PaketordnerFehlt),
                W::PaketordnerFehlt,
            ),
        ];
        for (konto, aendern, ende) in faelle {
            let mut s = probe();
            aendern(&mut s);
            nichts_getan(konto, &s, &Maschine::mit(STARTFORM), Ende::Wb(ende));
        }
        // a template that another account may write
        let mut s = probe();
        let mut liste = verwaltet();
        liste.eintraege[2].maske |= 0x2;
        s.vorlagen[0].1 = Ok((VORGABE.as_bytes().to_vec(), liste));
        nichts_getan(
            PERSON,
            &s,
            &Maschine::mit(STARTFORM),
            Ende::Wb(W::VorlageUnsicher),
        );
    }

    /// An account of Entra ID is entered like any other, with the same rule of the form as `wb laufordner anlegen`; a SID of
    /// another form ends with `wb.keine_person` before the system or the file is touched (decision of the orchestrator, 16.12.2026).
    #[test]
    fn an_account_of_entra_id_is_entered_and_a_wrong_form_is_refused() {
        use super::super::Ende as W;
        for entra in [
            "S-1-12-1-1-2-3-4",
            "S-1-12-1-0-0-0-0",
            "S-1-12-1-4294967295-4294967295-4294967295-4294967295",
            "S-1-12-1-1234567890-2345678901-3456789012-4123456789",
        ] {
            let s = probe();
            let m = Maschine::mit(STARTFORM);
            assert_eq!(
                einrichten(entra, &s, &m),
                Ok(vec![EINGERICHTET.to_owned()]),
                "{entra}"
            );
            assert_eq!(m.wert()["konten"], json!({ entra: { "person": null } }));
            assert_eq!(s.sid_gefragt.borrow().as_slice(), &[entra.to_owned()]);
            assert!(annehmbar(m.text().as_bytes()), "{entra}");
        }
        // a name that the system resolves to an account of Entra ID
        let mut s = probe();
        s.konto = Ok(Sid::aus_text("S-1-12-1-1-2-3-4").expect("sid"));
        let m = Maschine::mit(STARTFORM);
        assert!(einrichten("wer", &s, &m).is_ok());
        assert_eq!(
            m.wert()["konten"],
            json!({ "S-1-12-1-1-2-3-4": { "person": null } })
        );
        // counter-check: three and five parts, another authority, another first part, a leading zero, above `u32`
        for schlecht in [
            "S-1-12-1-1-2-3",
            "S-1-12-1-1-2-3-4-5",
            "S-1-12-2-1-2-3-4",
            "S-1-12-1-01-2-3-4",
            "S-1-12-1-1-2-3-04",
            "S-1-12-1-1-2-3-4294967296",
        ] {
            let s = probe();
            nichts_getan(
                schlecht,
                &s,
                &Maschine::mit(STARTFORM),
                Ende::Wb(W::KeinePerson),
            );
            assert!(s.sid_gefragt.borrow().is_empty(), "{schlecht}");
        }
        let mut s = probe();
        s.konto = Ok(Sid::aus_text("S-1-12-1-1-2-3").expect("sid"));
        nichts_getan(
            "wer",
            &s,
            &Maschine::mit(STARTFORM),
            Ende::Wb(W::KeinePerson),
        );
    }

    /// A service that refuses a call, hangs, or stands again after its start ends the call; the file is written by then, and the
    /// steps after it are not done.
    #[test]
    fn a_service_that_does_not_follow_ends_the_call() {
        for (i, schritt) in NEUSTART.iter().enumerate() {
            let ende = if schritt.ends_with("wb-halter") {
                Ende::DienstHalter
            } else {
                Ende::DienstModellweg
            };
            let pruefe = |m: &Maschine| {
                assert_eq!(einrichten(PERSON, &probe(), m), Err(ende), "{schritt}");
                assert_eq!(m.ablauf.borrow()[1..], NEUSTART[..=i], "{schritt}");
                assert_eq!(m.wert()["konten"], json!({ PERSON: { "person": null } }));
            };
            let mut m = Maschine::mit(STARTFORM);
            m.scheitert = Some((*schritt).to_owned());
            pruefe(&m);
            assert_eq!(m.pausen.get(), u32::try_from(i.min(2)).expect("small"));
            let mut m = Maschine::mit(STARTFORM);
            m.haengt = Some(((*schritt).to_owned(), Dienstzustand::Uebergang));
            pruefe(&m);
            assert!(m.pausen.get() >= BLICKE, "{schritt}: the whole time limit");
            if schritt.starts_with("start") {
                let mut m = Maschine::mit(STARTFORM);
                m.haengt = Some(((*schritt).to_owned(), Dienstzustand::Gestoppt));
                pruefe(&m);
                assert!(m.pausen.get() < BLICKE, "{schritt}: no waiting for nothing");
            }
        }
    }

    /// A stopped service is not asked to stop, one between two states is waited for, and an unknown state ends the call.
    #[test]
    fn the_state_of_a_service_decides_the_next_step() {
        let m = Maschine::mit(STARTFORM);
        m.stand.borrow_mut()[1].1 = Dienstzustand::Gestoppt;
        assert!(einrichten(PERSON, &probe(), &m).is_ok());
        assert_eq!(m.ablauf.borrow()[1..], NEUSTART[1..]);

        let m = Maschine::mit(STARTFORM);
        m.folge
            .borrow_mut()
            .extend([Ok(Dienstzustand::Uebergang), Ok(Dienstzustand::Uebergang)]);
        assert!(einrichten(PERSON, &probe(), &m).is_ok());
        assert_eq!(m.ablauf.borrow()[1..], NEUSTART);
        assert_eq!(m.pausen.get(), 4);

        let m = Maschine::mit(STARTFORM);
        m.folge
            .borrow_mut()
            .push_back(Err(winsys::Fehler::Os(1060)));
        assert_eq!(einrichten(PERSON, &probe(), &m), Err(Ende::DienstModellweg));
        assert_eq!(*m.ablauf.borrow(), ["ersetzen"]);
    }

    #[test]
    fn every_end_has_its_code_and_its_own_ascii_line() {
        let alle = [
            Ende::DateiFehlt,
            Ende::DateiUnsicher,
            Ende::DateiForm,
            Ende::DateiBelegt,
            Ende::Voll,
            Ende::DienstHalter,
            Ende::DienstModellweg,
        ];
        let mut zeilen: Vec<String> = alle.iter().map(|e| e.zeile()).collect();
        for e in alle {
            assert_eq!((e.rc(), e.ergebnis().strom), (69, Strom::Stderr), "{e:?}");
        }
        zeilen.extend([EINGERICHTET, BESTAND, ERSETZT].map(str::to_owned));
        for z in &zeilen {
            assert!(
                z.starts_with("wb.") && z.is_ascii() && z.len() <= 200,
                "{z}"
            );
        }
        let codes: std::collections::BTreeSet<&str> =
            zeilen.iter().filter_map(|z| z.split(": ").next()).collect();
        assert_eq!(codes.len(), zeilen.len());
        // an end of `wb` keeps its code and its line
        let w = super::super::Ende::NichtErhoeht;
        assert_eq!(Ende::Wb(w).ergebnis(), w.ergebnis());
    }

    #[test]
    fn the_errors_of_the_file_have_their_end() {
        use winsys::Fehler as F;
        for (f, e) in [
            (F::Fehlt, Ende::DateiFehlt),
            (F::Umgelenkt, Ende::DateiUnsicher),
            (F::Art, Ende::DateiUnsicher),
            (F::Fremd, Ende::DateiUnsicher),
            (F::Offen, Ende::DateiUnsicher),
            (F::ZuLang, Ende::DateiForm),
            (F::Os(32), Ende::DateiBelegt),
            (F::Volume, Ende::Wb(super::super::Ende::OrtFremd)),
            (F::Os(5), Ende::Wb(super::super::Ende::System)),
            (F::Zurueckgelesen, Ende::Wb(super::super::Ende::System)),
            (F::System, Ende::Wb(super::super::Ende::System)),
        ] {
            assert_eq!(datei_fehler(f), e, "{f:?}");
        }
    }

    /// The program knows exactly the one form of the call, and the subcommand is reached.
    #[test]
    fn the_call_has_exactly_one_argument() {
        let rufe = |a: &[&str]| {
            let mut s = probe();
            s.erhoeht = Ok(false);
            let a: Vec<String> = a.iter().map(|x| (*x).to_owned()).collect();
            super::super::ausfuehren(&a, &s)
        };
        assert_eq!(rufe(&["halter", "einrichten", PERSON]).rc, 77);
        for a in [
            &["halter"][..],
            &["halter", "einrichten"],
            &["halter", "einrichten", PERSON, ANDERE],
            &["halter", "entfernen", PERSON],
        ] {
            assert_eq!(rufe(a).rc, 64, "{a:?}");
        }
    }
}

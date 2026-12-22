//! The programs of the anchor under Unix: the service `werkbank-anker` (start steps 0 to 6, then the endpoint), its
//! check command `werkbank-anker pruefen`, the rollout `werkbank-ausrollen` and the client `werkbank-freigabe`. Each
//! `main` is one call of a function here; the order of checks lives in the core.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::Value;

use super::endpunkt::{self, Endpunkt, Gelesen, Leser};
use super::{
    Orte, PAKET_GRENZE, Unix, eintraege_messen, entfernen, kopieren, lies_datei, messen,
    modus_messen, name_ok, name_von_uid, oeffnen, ordner_ausduennen, ordner_offen_sichern,
    ordner_sichern, regulaer, schreibe_atomar, starte, umgebung_text, zufall_hex,
};
use crate::ausroller::{self, Aufruf, SCHEIN_GRENZE, ScheinDatei};
use crate::client;
use crate::codes::Code;
use crate::dienst::{self, Eingang, Liegend, Peer, Umgebung};
use crate::json::{kanon, lies_streng};
use crate::nachfuehren::{self, Kettenlage};
use crate::nachweis::WebAuthnEd25519;
use crate::orte::{self, System};
use crate::pruefbefehl::{self, Einrichtung, Kontolage};
use crate::rechte::{Konten, KontoArt, Rechte};
use crate::signatur::{Ed25519, Ed25519Signierer};
use crate::stamm::{Ablage, Stamm};
use crate::start;
use crate::zeilen::Zeile;
use crate::zustand::{Ausroller, Dienst, Rueckmeldung};

/// The time for the first line of a connection and for each further one (section 8.1).
pub const LESEFRIST: Duration = Duration::from_secs(10);
/// The time for writing an answer.
pub const SCHREIBFRIST: Duration = Duration::from_secs(10);
/// The time the client waits for an answer: a confirmation copies the package.
pub const ANTWORTFRIST: Duration = Duration::from_secs(120);
/// The most connections the service serves at once; a further one is closed without an answer.
pub const VERBINDUNGEN: usize = 16;
/// The most connections of one account at once (section 8.1). `orchestrator_konto` and root have places of their own:
/// all other accounts together hold at most `VERBINDUNGEN - 2 * JE_KONTO`, so no other account locks them out.
pub const JE_KONTO: usize = 4;
/// The longest time of one connection; after it the service closes the connection (section 8.1).
pub const HOECHSTDAUER: Duration = Duration::from_secs(60);
/// The pause after a failed `accept` (for instance no free descriptor), so that the loop does not spin.
const ANNAHME_PAUSE: Duration = Duration::from_millis(100);

#[allow(
    clippy::print_stderr,
    reason = "the one line of a program for the system log (section 8.2)"
)]
fn ende(code: Code) -> u8 {
    eprintln!("{}", code.zeile());
    code.programm_exit()
}

// ------------------------------------------------------------------ chain

/// Opens the files of a chain without following a link, new files with `modus`.
#[derive(Debug, Clone, Copy)]
pub struct KettenOeffner {
    /// The mode of a new file.
    pub modus: u32,
}

impl KettenOeffner {
    fn optionen(self) -> OpenOptions {
        let mut o = OpenOptions::new();
        o.read(true)
            .mode(self.modus)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits().cast_signed());
        o
    }
}

impl formate::kette::Oeffner for KettenOeffner {
    fn sperre(&self, pfad: &Path) -> io::Result<File> {
        self.optionen().append(true).create(true).open(pfad)
    }

    fn monat_anhaengen(&self, pfad: &Path, neu: bool) -> io::Result<File> {
        self.optionen().append(true).create_new(neu).open(pfad)
    }

    fn monat_lesen(&self, pfad: &Path) -> io::Result<File> {
        self.optionen().open(pfad)
    }

    fn laenge(&self, pfad: &Path) -> io::Result<u64> {
        self.optionen().open(pfad)?.metadata().map(|m| m.len())
    }
}

/// Appends the lines to the chain `quelle` in `ordner`. A line that cannot be written goes to stderr as a code; the
/// result is false then.
#[allow(
    clippy::print_stderr,
    reason = "the one line of a program for the system log (section 8.2)"
)]
#[must_use]
pub fn kette(ordner: &Path, quelle: &str, modus: u32, jetzt_ms: u64, zeilen: &[Zeile]) -> bool {
    let mut gut = true;
    for z in zeilen {
        let zeit = i64::try_from(jetzt_ms).unwrap_or(i64::MAX);
        let o = KettenOeffner { modus };
        if let Err(e) = formate::kette::anhaengen_zeile_mit(&o, ordner, quelle, zeit, &z.felder()) {
            eprintln!("{}: kette {}", Code::Intern.text(), e.code());
            gut = false;
        }
    }
    gut
}

// ------------------------------------------------------------------ state files

fn json_lesen<T: for<'de> Deserialize<'de>>(pfad: &Path, grenze: u64) -> Option<T> {
    let bytes = lies_datei(pfad, grenze)?;
    serde_json::from_value(lies_streng(&bytes)?).ok()
}

fn json_schreiben<T: serde::Serialize>(
    ordner: &Path,
    name: &str,
    wert: &T,
    modus: rustix::fs::RawMode,
) -> bool {
    let Some(text) = serde_json::to_value(wert).ok().and_then(|v| kanon(&v)) else {
        return false;
    };
    schreibe_atomar(ordner, name, text.as_bytes(), modus).is_ok()
}

/// The largest state file in bytes.
pub const ZUSTAND_GRENZE: u64 = 64 << 20;

/// The key file of the store: `{"kid", "seed"}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Schluesseldatei {
    kid: String,
    seed: String,
}

/// The key of the service from the key store: a regular file, no link, owned by the own uid, mode without bits for
/// group and others (`anker.schluessel_rechte`); then its form (`anker.intern`).
///
/// # Errors
/// `Code::SchluesselRechte` or `Code::Intern`.
pub fn schluessel_laden(orte: &Orte) -> Result<Ed25519Signierer, Code> {
    let pfad = orte.datei(orte::schluessel(orte.system()), orte::SCHLUESSEL_DATEI);
    let (datei, st) = oeffnen(&pfad).map_err(|_| Code::SchluesselRechte)?;
    let eigen = rustix::process::geteuid().as_raw();
    if !regulaer(&st) || st.st_uid != eigen || st.st_mode & 0o077 != 0 {
        return Err(Code::SchluesselRechte);
    }
    let bytes = super::lesen_bis(datei, 4096).map_err(|_| Code::Intern)?;
    let s: Schluesseldatei = lies_streng(&bytes)
        .and_then(|v| serde_json::from_value(v).ok())
        .ok_or(Code::Intern)?;
    let seed: [u8; 32] = STANDARD
        .decode(s.seed)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or(Code::Intern)?;
    Ok(Ed25519Signierer::aus_seed(&s.kid, seed))
}

// ------------------------------------------------------------------ service

struct StartUnix {
    u: Unix,
    endpunkt: Option<Endpunkt>,
    /// The shield against a core image: [`kernabbild::abschirmen`] (test seam: a test puts a refusal in its place).
    abschirmen: fn() -> Result<kernabbild::Abgeschirmt, kernabbild::Abbruch>,
}

impl Konten for StartUnix {
    fn art(&self, name: &str) -> KontoArt {
        self.u.art(name)
    }
    fn frei(&self, name: &str) -> bool {
        self.u.frei(name)
    }
}

impl Ablage for StartUnix {
    fn system(&self) -> System {
        self.u.system()
    }
    fn rechte(&self, pfad: &str) -> Option<Rechte> {
        self.u.rechte(pfad)
    }
    fn lies(&self, pfad: &str, grenze: usize) -> Option<Vec<u8>> {
        self.u.lies(pfad, grenze)
    }
}

impl start::Plattform for StartUnix {
    #[allow(
        clippy::print_stderr,
        reason = "the note of kernabbild goes to the system log"
    )]
    fn kernabbild_abschirmen(&mut self) -> bool {
        match (self.abschirmen)() {
            Ok(a) => {
                if let Some(h) = a.hinweis {
                    eprintln!("kernabbild: {}", h.text());
                }
                true
            }
            Err(_) => false,
        }
    }

    fn eigenes_konto(&self) -> String {
        name_von_uid(rustix::process::geteuid().as_raw())
    }

    fn endpunkt_anlegen(&mut self) -> bool {
        let pfad = self.u.orte.pfad(orte::endpunkt(self.u.orte.system()));
        self.endpunkt = Endpunkt::anlegen(&pfad);
        self.endpunkt.is_some()
    }

    fn modus(&self, pfad: &str) -> Option<u32> {
        modus_messen(&self.u.orte.pfad(pfad))
    }

    fn eintraege(&self, ordner: &str) -> Option<Vec<start::Eintrag>> {
        let basis = ordner.trim_end_matches('/');
        let e = eintraege_messen(&self.u.orte.pfad(ordner))?;
        Some(
            e.into_iter()
                .map(|(rel, ordner)| start::Eintrag {
                    pfad: format!("{basis}/{rel}"),
                    ordner,
                })
                .collect(),
        )
    }
}

/// The inbox and the nonces of the service.
pub struct EingangUnix<'o> {
    /// The places.
    pub orte: &'o Orte,
}

impl Eingang for EingangUnix<'_> {
    fn paket_kopieren(&mut self, name: &str) -> Option<String> {
        if !name_ok(name) {
            return None;
        }
        let s = self.orte.system();
        let von = self.orte.datei(orte::eingang(s), name);
        let pakete = self.orte.pfad(orte::zustand(s)).join("pakete");
        ordner_sichern(&pakete).ok()?;
        kopieren(&von, &pakete, "", PAKET_GRENZE)
    }

    fn nonce(&mut self, _zaehler: u64) -> String {
        // without randomness the challenge carries an empty nonce, which no proof can answer (fail closed)
        zufall_hex().unwrap_or_default()
    }

    fn liegender_schein(&self) -> Liegend {
        liegender_schein(self.orte)
    }
}

/// The slip in `ausrollen/` ([`Liegend`]): a file that is no regular file, too large or without an id is `Unlesbar`.
fn liegender_schein(orte: &Orte) -> Liegend {
    let pfad = orte.datei(orte::ausrollen(orte.system()), orte::SCHEIN);
    if let Err(e) = std::fs::symlink_metadata(&pfad)
        && e.kind() == io::ErrorKind::NotFound
    {
        return Liegend::Keiner;
    }
    lies_datei(&pfad, SCHEIN_GRENZE)
        .and_then(|b| lies_streng(&b))
        .and_then(|v| {
            v.get("daten")
                .and_then(|d| d.get("kennung"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .map_or(Liegend::Unlesbar, Liegend::Schein)
}

/// Everything the service holds between requests.
pub struct Dienstlage {
    /// The places.
    pub orte: Orte,
    /// The root file, read once at the start.
    pub stamm: Stamm,
    /// The key for rollout slips.
    pub signierer: Ed25519Signierer,
    /// The time the service was loaded.
    pub laden_ms: u64,
    /// The state, one request at a time.
    pub zustand: Mutex<Dienst>,
}

/// The state of the service from its file, or `None`.
#[must_use]
pub fn dienst_zustand_lesen(orte: &Orte) -> Option<Dienst> {
    let s = orte.system();
    json_lesen(
        &orte.datei(orte::zustand(s), orte::DIENST_ZUSTAND),
        ZUSTAND_GRENZE,
    )
}

/// The most bytes of the chain `ausrollen` the service reads (section 8.6); a longer chain is not proven.
pub const KETTE_GRENZE: u64 = 16 << 20;

/// The chain `ausrollen` in `rueckmeldung/protokoll` (section 8.6). The folder must be a folder of root without a link
/// that no group and no other account may write; the check of contract 5 (section 5.4) must be green; every month file
/// is a regular file of root, read without following a link, ending with a line feed. No folder: [`Kettenlage::Fehlt`].
#[must_use]
pub fn kette_ausrollen_lesen(orte: &Orte) -> Kettenlage {
    let ordner = orte.datei(orte::rueckmeldung(orte.system()), orte::AUSROLLEN_KETTE);
    let gebrochen = |grund: &str| Kettenlage::Gebrochen(grund.to_owned());
    let st = match rustix::fs::statat(
        rustix::fs::CWD,
        &ordner,
        rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
    ) {
        Ok(st) => st,
        Err(rustix::io::Errno::NOENT) => return Kettenlage::Fehlt,
        Err(_) => return gebrochen("ordner_nicht_lesbar"),
    };
    let ordner_gut = rustix::fs::FileType::from_raw_mode(st.st_mode)
        == rustix::fs::FileType::Directory
        && st.st_uid == orte.root_uid()
        && st.st_mode & 0o022 == 0;
    if !ordner_gut {
        return gebrochen("ordner_rechte");
    }
    match formate::kette::pruefe_quelle(&ordner, "ausrollen", formate::kette::NULL_HASH, None) {
        Ok(p) if p.ok() => {}
        Ok(p) => {
            return gebrochen(&p.bruch.map_or_else(String::new, |b| b.grund));
        }
        Err(e) => return gebrochen(&e.code()),
    }
    let Ok(eintraege) = std::fs::read_dir(&ordner) else {
        return gebrochen("ordner_nicht_lesbar");
    };
    let mut monate = Vec::new();
    for e in eintraege {
        let Ok(e) = e else {
            return gebrochen("ordner_nicht_lesbar");
        };
        let name = e.file_name().to_string_lossy().into_owned();
        let monat = name
            .strip_prefix("ausrollen-")
            .and_then(|r| r.strip_suffix(".jsonl"));
        if monat.is_some_and(|m| m.len() == 7) {
            monate.push(name);
        }
    }
    monate.sort();
    let mut zeilen = Vec::new();
    let mut gelesen: u64 = 0;
    for name in monate {
        let Ok((datei, st)) = oeffnen(&ordner.join(&name)) else {
            return gebrochen("datei_nicht_lesbar");
        };
        if !regulaer(&st) || st.st_uid != orte.root_uid() {
            return gebrochen("datei_rechte");
        }
        let Ok(bytes) = super::lesen_bis(datei, KETTE_GRENZE) else {
            return gebrochen("datei_nicht_lesbar");
        };
        gelesen = gelesen.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        if gelesen > KETTE_GRENZE {
            return gebrochen("zu_gross");
        }
        let Ok(text) = String::from_utf8(bytes) else {
            return gebrochen("kein_utf8");
        };
        let Some(rumpf) = text.strip_suffix('\n').or(text.is_empty().then_some("")) else {
            return gebrochen("letzte_zeile_unvollstaendig");
        };
        if !rumpf.is_empty() {
            zeilen.extend(rumpf.split('\n').map(str::to_owned));
        }
    }
    Kettenlage::Zeilen(zeilen)
}

/// The report of the rollout in `rueckmeldung/` (section 8.4), only from a regular file of root without a link.
#[must_use]
pub fn rueckmeldung_lesen(orte: &Orte) -> Option<Rueckmeldung> {
    let pfad = orte.datei(orte::rueckmeldung(orte.system()), orte::STAND);
    let (datei, st) = oeffnen(&pfad).ok()?;
    if !regulaer(&st) || st.st_uid != orte.root_uid() {
        return None;
    }
    let bytes = super::lesen_bis(datei, 65_536).ok()?;
    serde_json::from_value(lies_streng(&bytes)?).ok()
}

impl Dienstlage {
    fn zustand_schreiben(&self, z: &Dienst) -> bool {
        let ordner = self.orte.pfad(orte::zustand(self.orte.system()));
        json_schreiben(&ordner, orte::DIENST_ZUSTAND, z, 0o600)
    }

    /// Puts a new slip into `ausrollen/`: the old slip away, the package of the slip from `zustand/pakete/`, then the
    /// slip itself.
    fn schein_ablegen(&self, schein: &Value) -> bool {
        let s = self.orte.system();
        let ordner = self.orte.pfad(orte::ausrollen(s));
        let Some(paket) = schein
            .get("daten")
            .and_then(|d| d.get("paket_sha256"))
            .and_then(Value::as_str)
        else {
            return false;
        };
        let quelle = self.orte.pfad(orte::zustand(s)).join("pakete").join(paket);
        let Some(bytes) = lies_datei(&quelle, PAKET_GRENZE) else {
            return false;
        };
        let Some(text) = kanon(schein) else {
            return false;
        };
        entfernen(&ordner, orte::SCHEIN).is_ok()
            && schreibe_atomar(&ordner, orte::PAKET, &bytes, 0o600).is_ok()
            && schreibe_atomar(&ordner, orte::SCHEIN, text.as_bytes(), 0o600).is_ok()
    }

    /// Takes the slip in `ausrollen/` away if the state `z` names it as aborted (section 8.4, decision of the
    /// orchestrator, 22.12.2026). A slip of another id stays. If it cannot be removed, or its id cannot be read, a note
    /// goes to the system log; the abort stays in the state while the file lies there ([`dienst::aufraeumen`]), and the
    /// next request tries again.
    #[allow(
        clippy::print_stderr,
        reason = "the one line of a program for the system log (section 8.2)"
    )]
    fn abgebrochenen_schein_entfernen(&self, z: &Dienst) {
        if z.abbrueche.is_empty() {
            return;
        }
        let ordner = self.orte.pfad(orte::ausrollen(self.orte.system()));
        let grund = match liegender_schein(&self.orte) {
            Liegend::Schein(k) if z.abbrueche.contains(&k) => entfernen(&ordner, orte::SCHEIN)
                .err()
                .map(|_| "nicht_entfernt"),
            Liegend::Schein(_) | Liegend::Keiner => None,
            Liegend::Unlesbar => Some("nicht_lesbar"),
        };
        if let Some(grund) = grund {
            eprintln!("{}: abgebrochener schein {grund}", Code::Intern.text());
        }
    }

    /// One request line: the report of the rollout first, then the core, then chain, state and slip, and after every
    /// request the package copies the service no longer needs away (section 8.4). The answer line.
    pub fn bearbeite(&self, peer: &Peer, zeile: &[u8]) -> String {
        let mut z = match self.zustand.lock() {
            Ok(z) => z,
            Err(vergiftet) => vergiftet.into_inner(),
        };
        let antwort = self.anfrage(&mut z, peer, zeile);
        self.pakete_ausduennen(&z);
        antwort
    }

    /// Removes every copy in `zustand/pakete` that neither the state `z` nor the report of the rollout names (OPEN 25).
    /// The report counts too: a rollout that ends during a request names its version before the next request takes it
    /// over. A failure changes nothing for the answer; the copy goes with the next request.
    fn pakete_ausduennen(&self, z: &Dienst) {
        let mut behalten = z.pakete_behalten();
        if let Some(m) = rueckmeldung_lesen(&self.orte) {
            behalten.insert(m.laufend.paket_sha256);
            behalten.extend(m.vorgaenger.map(|v| v.paket_sha256));
        }
        let pakete = self
            .orte
            .pfad(orte::zustand(self.orte.system()))
            .join("pakete");
        let _ = ordner_ausduennen(&pakete, &behalten);
    }

    /// The request itself on the state `z`, see [`Dienstlage::bearbeite`].
    fn anfrage(&self, z: &mut Dienst, peer: &Peer, zeile: &[u8]) -> String {
        self.anfrage_um(z, peer, zeile, super::jetzt_ms)
    }

    /// [`Dienstlage::anfrage`] with the clock `uhr` (test seam: the service calls it with the clock of the system).
    #[allow(
        clippy::print_stderr,
        reason = "the one line of a program for the system log (section 8.2)"
    )]
    fn anfrage_um(&self, z: &mut Dienst, peer: &Peer, zeile: &[u8], uhr: fn() -> u64) -> String {
        // the running version from the chain of the rollout (section 8.6); a version taken over is written before the
        // request: if that fails, the request ends internal and the state stays as it was. A version the chain does not
        // prove leaves the state and lets the orchestrator alone confirm nothing (fail closed).
        let lage = kette_ausrollen_lesen(&self.orte);
        let rueck = rueckmeldung_lesen(&self.orte);
        let alt = z.clone();
        let stand_belegt =
            match nachfuehren::nachfuehren(z, &lage, rueck.as_ref(), &self.stamm, &Ed25519) {
                Ok(true) if !self.zustand_schreiben(z) => {
                    *z = alt;
                    eprintln!("{}: zustand", Code::Intern.text());
                    return intern_antwort();
                }
                Ok(_) => true,
                Err(b) => {
                    let grund = match &lage {
                        Kettenlage::Gebrochen(g) => g.as_str(),
                        _ => "",
                    };
                    eprintln!(
                        "{}: kette ausrollen {} {grund}",
                        Code::Intern.text(),
                        b.text()
                    );
                    false
                }
            };
        let vorher = z.clone();
        let jetzt = uhr();
        let mut eingang = EingangUnix { orte: &self.orte };
        let mut u = Umgebung {
            stamm: &self.stamm,
            jetzt_ms: jetzt,
            laden_ms: self.laden_ms,
            signaturen: &Ed25519,
            geraete: &WebAuthnEd25519,
            signierer: &self.signierer,
            eingang: &mut eingang,
            stand_belegt,
        };
        let e = dienst::bearbeite(&mut u, z, peer, zeile);
        // the line comes before the effect: without it there is no slip and no new state (fail closed)
        let protokoll = self.orte.pfad(orte::protokoll(self.orte.system()));
        if !kette(&protokoll, "anker", 0o644, jetzt, &e.zeilen) {
            *z = vorher;
            return intern_antwort();
        }
        // the state before the slip: a slip the state does not know could be rolled out, a state with a slip that was
        // never laid cannot
        if *z != vorher && !self.zustand_schreiben(z) {
            *z = vorher;
            return intern_antwort();
        }
        if !e
            .ausrollschein
            .as_ref()
            .is_none_or(|s| self.schein_ablegen(s))
        {
            *z = vorher;
            // back to the state before; if that fails too, the written state only names a slip that is not there
            let _ = self.zustand_schreiben(z);
            return intern_antwort();
        }
        // after the state: the abort is on the disk before its slip goes
        self.abgebrochenen_schein_entfernen(z);
        kanon(&e.antwort).unwrap_or_else(intern_antwort)
    }
}

fn intern_antwort() -> String {
    let c = Code::Intern;
    serde_json::json!({"code": c.text(), "grund": c.grund(), "ok": false}).to_string()
}

/// One connection: the peer measured before the first byte (no uid: closed without an answer), then line by line, for
/// at most [`HOECHSTDAUER`].
pub fn verbindung(lage: &Dienstlage, strom: &UnixStream) {
    let Some(uid) = endpunkt::peer_uid(strom) else {
        return;
    };
    verbindung_bis(lage, strom, uid, Instant::now() + HOECHSTDAUER);
}

/// One connection of the measured `uid` until `ende`: each line waits at most [`LESEFRIST`] and never past `ende`.
fn verbindung_bis(lage: &Dienstlage, strom: &UnixStream, uid: u32, ende: Instant) {
    let peer = Peer {
        konto: Some(name_von_uid(uid)),
        eingeschlossen: false,
    };
    let mut leser = Leser::default();
    loop {
        let rest = ende.saturating_duration_since(Instant::now());
        if rest.is_zero() {
            return;
        }
        let (zeile, weiter) = match leser.zeile(strom, LESEFRIST.min(rest)) {
            Gelesen::Zeile(z) => (z, true),
            Gelesen::ZuGross(z) => (z, false),
            Gelesen::Ende => return,
        };
        let antwort = lage.bearbeite(&peer, &zeile);
        if endpunkt::schreiben(strom, antwort.as_bytes(), SCHREIBFRIST).is_err() || !weiter {
            return;
        }
    }
}

/// The connections being served: per account, and those of all accounts without a place of their own.
#[derive(Debug, Default)]
struct Belegung {
    je_konto: BTreeMap<u32, usize>,
    fremde: usize,
}

impl Belegung {
    /// Takes a place for a connection of `uid` (`vorrang`: the orchestrator or root, with places of their own). `false`
    /// when the account holds [`JE_KONTO`] already, or when the places of the other accounts are taken.
    fn nehmen(&mut self, uid: u32, vorrang: bool) -> bool {
        let eigene = self.je_konto.get(&uid).copied().unwrap_or(0);
        if eigene >= JE_KONTO || (!vorrang && self.fremde >= VERBINDUNGEN - 2 * JE_KONTO) {
            return false;
        }
        self.je_konto.insert(uid, eigene + 1);
        if !vorrang {
            self.fremde += 1;
        }
        true
    }

    /// Gives back a place taken with [`Belegung::nehmen`].
    fn geben(&mut self, uid: u32, vorrang: bool) {
        if let Some(n) = self.je_konto.get_mut(&uid) {
            *n = n.saturating_sub(1);
        }
        if !vorrang {
            self.fremde = self.fremde.saturating_sub(1);
        }
    }
}

/// The account `uid` has places of its own: root, or the measured account of `orchestrator_konto`.
fn vorrang(uid: u32, root: u32, orchestrator: Option<u32>) -> bool {
    uid == root || Some(uid) == orchestrator
}

/// Serves the endpoint: one thread per connection, at most [`JE_KONTO`] per account and [`VERBINDUNGEN`] in all, each for
/// at most [`HOECHSTDAUER`].
pub fn dienen(endpunkt: &Endpunkt, lage: &Arc<Dienstlage>) {
    dienen_bis(endpunkt, lage, HOECHSTDAUER);
}

/// [`dienen`] with the longest time `dauer` of one connection (test seam: the service calls it with [`HOECHSTDAUER`]).
fn dienen_bis(endpunkt: &Endpunkt, lage: &Arc<Dienstlage>, dauer: Duration) {
    let belegung = Arc::new(Mutex::new(Belegung::default()));
    let orchestrator = super::uid_von_name(&lage.stamm.orchestrator_konto);
    let root = lage.orte.root_uid();
    for strom in endpunkt.hoerer.incoming() {
        let Ok(strom) = strom else {
            std::thread::sleep(ANNAHME_PAUSE);
            continue;
        };
        // the peer before the first byte; without a uid the connection closes without an answer
        let Some(uid) = endpunkt::peer_uid(&strom) else {
            continue;
        };
        let vorrang = vorrang(uid, root, orchestrator);
        let genommen = belegung
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .nehmen(uid, vorrang);
        if !genommen {
            continue;
        }
        let (lage, b) = (Arc::clone(lage), Arc::clone(&belegung));
        let ende = Instant::now() + dauer;
        let gestartet = std::thread::Builder::new().spawn(move || {
            verbindung_bis(&lage, &strom, uid, ende);
            b.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .geben(uid, vorrang);
        });
        if gestartet.is_err() {
            belegung
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .geben(uid, vorrang);
        }
    }
}

/// `werkbank-anker` with its arguments: `pruefen` is the check command, everything else the start of the service.
#[must_use]
pub fn anker(argumente: &[OsString]) -> ExitCode {
    ExitCode::from(anker_unter(&Orte::fest(), argumente))
}

/// [`anker`] at the places `orte` (test seam: the program calls it with [`Orte::fest`]); the exit.
#[must_use]
fn anker_unter(orte: &Orte, argumente: &[OsString]) -> u8 {
    let orte = orte.clone();
    if argumente.first().is_some_and(|a| a == "pruefen") {
        return pruefen(&orte, argumente);
    }
    let mut s = StartUnix {
        u: Unix { orte: orte.clone() },
        endpunkt: None,
        abschirmen: kernabbild::abschirmen,
    };
    let stamm = match start::start(&mut s, argumente) {
        Ok(stamm) => stamm,
        Err(code) => return ende(code),
    };
    let Some(endpunkt) = s.endpunkt.take() else {
        return ende(Code::Intern);
    };
    let signierer = match schluessel_laden(&orte) {
        Ok(k) => k,
        Err(code) => return ende(code),
    };
    let Some(zustand) = dienst_zustand_lesen(&orte) else {
        return ende(Code::Intern);
    };
    let lage = Arc::new(Dienstlage {
        orte,
        stamm,
        signierer,
        laden_ms: super::jetzt_ms(),
        zustand: Mutex::new(zustand),
    });
    dienen(&endpunkt, &lage);
    ende(Code::Intern)
}

// ------------------------------------------------------------------ check command

/// The places the check command measures (proposal, OPEN of the contract): the hook program and its rule file in the
/// core, the entry of the hook in the managed settings of the harness, the program of the harness.
#[must_use]
pub fn einrichtung_orte(s: System) -> [&'static str; 4] {
    match s {
        System::Macos => [
            "/Library/Werkbank/bin/werkbank-gate",
            "/Library/Werkbank/gate/regeln.json",
            "/Library/Application Support/ClaudeCode/managed-settings.json",
            "/usr/local/bin/claude",
        ],
        System::Linux | System::Windows => [
            "/usr/lib/werkbank/werkbank-gate",
            "/usr/lib/werkbank/gate/regeln.json",
            "/etc/claude-code/managed-settings.json",
            "/usr/bin/claude",
        ],
    }
}

/// Every command of the hooks in an entry of the managed settings (`hooks.<event>[].hooks[].command`), sorted; the
/// first one that is not bound for `system` ([`pruefbefehl::gebunden`]), or the first one at all. Empty if there is
/// none (then the hook is not bound).
#[must_use]
pub fn hook_befehl(system: System, eintrag: &Value) -> String {
    let mut befehle: Vec<&str> = eintrag
        .get("hooks")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|m| m.values())
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|g| g.get("hooks").and_then(Value::as_array))
        .flatten()
        .map(|h| h.get("command").and_then(Value::as_str).unwrap_or(""))
        .collect();
    befehle.sort_unstable();
    befehle
        .iter()
        .find(|b| !pruefbefehl::gebunden(system, "", b))
        .or(befehle.first())
        .map_or_else(String::new, |b| (*b).to_owned())
}

/// What could not be measured: no owner, writable and readable for every account, a link, ancestors not in order. Never
/// empty lists, which would mean "measured: nobody" (fail closed).
pub(crate) fn fehlt() -> Rechte {
    Rechte {
        besitzer: String::new(),
        schreibbar: vec!["alle".to_owned()],
        lesbar: vec!["alle".to_owned()],
        verweis: true,
        vorfahren_ok: false,
    }
}

/// The rights of the program the hook command names: measured at the path of its program (the command up to the first
/// space), which must be absolute and canonical (no link anywhere on the way, no `.` or `..`). Anything else counts as
/// not measured.
fn hook_programm(u: &Unix, befehl: &str) -> Rechte {
    let befehl = befehl.split_once(' ').map_or(befehl, |(p, _)| p);
    let pfad = u.orte.pfad(befehl);
    // compared as text: a path compares `.` away. The root of the test may itself lie behind a link (macOS `/var`);
    // production has `/`.
    let kanonisch = std::fs::canonicalize(&u.orte.wurzel)
        .ok()
        .zip(std::fs::canonicalize(&pfad).ok())
        .and_then(|(w, k)| {
            k.strip_prefix(&w)
                .ok()
                .and_then(|r| r.to_str())
                .map(|r| format!("/{r}"))
        })
        .is_some_and(|k| k == befehl);
    if !kanonisch {
        return fehlt();
    }
    messen(&u.orte, &pfad).unwrap_or_else(fehlt)
}

/// The own account of the orchestrator for the check command (section 9.4): measured under Linux after the root file,
/// the code of the root file if it cannot be loaded. Under macOS the check is not built: never green. One function with
/// both bodies, so that no mutant stands in a function the build of the other system does not compile.
#[allow(
    clippy::let_and_return,
    reason = "each system binds its own body to the one name `lage`"
)]
fn konto_lage(u: &Unix) -> Kontolage {
    #[cfg(target_os = "linux")]
    let lage = match crate::stamm::laden(u) {
        Ok(s) => Kontolage::Gemessen(Box::new(super::konto::messen(
            &u.orte,
            &s.orchestrator_konto,
            &s.anker_konto,
        ))),
        Err(code) => Kontolage::Stamm(code),
    };
    #[cfg(not(target_os = "linux"))]
    let lage = {
        let _ = u;
        Kontolage::NichtGebaut
    };
    lage
}

#[allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "the codes of the check command are its output, its notes go to stderr (section 9.4)"
)]
fn pruefen(orte: &Orte, argumente: &[OsString]) -> u8 {
    let r = pruefen_ergebnis(orte, argumente);
    for c in &r.codes {
        println!("{}", c.text());
    }
    for v in &r.vermerke {
        eprintln!("{v}");
    }
    r.exit
}

/// The check command at the places `orte`: exit and codes ([`pruefbefehl::pruefen`]).
fn pruefen_ergebnis(orte: &Orte, argumente: &[OsString]) -> pruefbefehl::Ergebnis {
    let u = Unix { orte: orte.clone() };
    let [_, regeln, eintrag, harness] =
        einrichtung_orte(orte.system()).map(|p| u.rechte(p).unwrap_or_else(fehlt));
    let befehl = u
        .lies(einrichtung_orte(orte.system())[2], 1 << 20)
        .and_then(|b| lies_streng(&b))
        .map_or_else(String::new, |v| hook_befehl(orte.system(), &v));
    let e = Einrichtung {
        hook_programm: hook_programm(&u, &befehl),
        regeldatei: regeln,
        hook_eintrag: eintrag,
        harness_programm: harness,
        hook_befehl: befehl,
        system: orte.system(),
        // the folder of the MSI is Windows only; Linux and macOS have a fixed core folder
        installationsordner: String::new(),
        konto: konto_lage(&u),
    };
    pruefbefehl::pruefen(argumente, &e, &u)
}

// ------------------------------------------------------------------ rollout

/// The platform of the rollout.
pub struct AusrollerUnix {
    /// Accounts, rights and files.
    pub u: Unix,
}

impl AusrollerUnix {
    fn endung(&self) -> &'static str {
        match self.u.orte.system() {
            System::Macos => ".pkg",
            System::Linux => ".deb",
            System::Windows => ".msi",
        }
    }

    fn pakete(&self) -> PathBuf {
        self.u
            .orte
            .pfad(orte::ausroller(self.u.orte.system()))
            .join("pakete")
    }
}

impl Konten for AusrollerUnix {
    fn art(&self, name: &str) -> KontoArt {
        self.u.art(name)
    }
    fn frei(&self, name: &str) -> bool {
        self.u.frei(name)
    }
}

impl Ablage for AusrollerUnix {
    fn system(&self) -> System {
        self.u.system()
    }
    fn rechte(&self, pfad: &str) -> Option<Rechte> {
        self.u.rechte(pfad)
    }
    fn lies(&self, pfad: &str, grenze: usize) -> Option<Vec<u8>> {
        self.u.lies(pfad, grenze)
    }
}

impl ausroller::Plattform for AusrollerUnix {
    fn jetzt_ms(&self) -> u64 {
        super::jetzt_ms()
    }

    fn schein_oeffnen(&mut self) -> Option<ScheinDatei> {
        let pfad = self
            .u
            .orte
            .datei(orte::ausrollen(self.u.orte.system()), orte::SCHEIN);
        let vorher = std::fs::symlink_metadata(&pfad).ok()?;
        if vorher.file_type().is_symlink() {
            return Some(ScheinDatei {
                besitzer: String::new(),
                regulaer: false,
                verweis: true,
                groesse: 0,
                bytes: Vec::new(),
            });
        }
        let (datei, st) = oeffnen(&pfad).ok()?;
        Some(ScheinDatei {
            besitzer: name_von_uid(st.st_uid),
            regulaer: regulaer(&st),
            verweis: false,
            groesse: u64::try_from(st.st_size).unwrap_or(u64::MAX),
            bytes: super::lesen_bis(datei, SCHEIN_GRENZE).ok()?,
        })
    }

    fn abgebrochen(&self, kennung: &str) -> bool {
        // an unreadable state of the service counts as aborted (fail closed)
        dienst_zustand_lesen(&self.u.orte).is_none_or(|z| z.abbrueche.iter().any(|a| a == kennung))
    }

    fn paket_kopieren(&mut self, _paket_sha256: &str) -> Option<String> {
        let von = self
            .u
            .orte
            .datei(orte::ausrollen(self.u.orte.system()), orte::PAKET);
        let pakete = self.pakete();
        ordner_sichern(&pakete).ok()?;
        kopieren(&von, &pakete, self.endung(), PAKET_GRENZE)
    }

    fn kopie_pfad(&self, paket_sha256: &str) -> String {
        self.pakete()
            .join(format!("{paket_sha256}{}", self.endung()))
            .to_string_lossy()
            .into_owned()
    }

    fn starte(&mut self, a: &Aufruf) -> i32 {
        let Some(umgebung) = umgebung_text(a.umgebung) else {
            return -1;
        };
        // the fixed programs lie at their fixed places; only a test moves them under its root
        let programm = self.u.orte.pfad(a.programm);
        starte(&programm.to_string_lossy(), &a.argumente, &umgebung)
    }
}

/// The state of the rollout from its own folder (root, no bits for group and others), or `None`.
#[must_use]
pub fn ausroller_zustand_lesen(orte: &Orte) -> Option<Ausroller> {
    let ordner = orte.pfad(orte::ausroller(orte.system()));
    let st = rustix::fs::statat(
        rustix::fs::CWD,
        &ordner,
        rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
    )
    .ok()?;
    let fuer_andere = st.st_mode & 0o077 != 0;
    let ordner_gut = rustix::fs::FileType::from_raw_mode(st.st_mode)
        == rustix::fs::FileType::Directory
        && st.st_uid == orte.root_uid()
        && !fuer_andere;
    if !ordner_gut {
        return None;
    }
    json_lesen(&ordner.join(orte::AUSROLLER_ZUSTAND), ZUSTAND_GRENZE)
}

/// `werkbank-ausrollen`: steps A1 to A12 against the fixed places; after A12 the own state, the report for the
/// service and the chain `ausrollen`.
#[must_use]
pub fn ausrollen(argumente: &[OsString]) -> ExitCode {
    ExitCode::from(ausrollen_unter(&Orte::fest(), argumente))
}

/// [`ausrollen`] at the places `orte` (test seam: the program calls it with [`Orte::fest`]).
#[must_use]
fn ausrollen_unter(orte: &Orte, argumente: &[OsString]) -> u8 {
    let mut p = AusrollerUnix {
        u: Unix { orte: orte.clone() },
    };
    // A1 and A2 come first; the core ends a run without a state after them with `anker.intern`
    let vorher = ausroller_zustand_lesen(orte);
    let e = ausroller::ausrollen(&mut p, &Ed25519, argumente, vorher.as_ref());
    nach_dem_lauf(orte, vorher.as_ref(), &e, super::jetzt_ms())
}

/// After a run of the rollout with the state `vorher` before it. On success the own state, then the chain, then the
/// report for the service (owned by root, 0644) only after its line; a missing line of the chain is `anker.intern` (the
/// state stays written: the installation happened). A state that cannot be written is `anker.intern` without line and
/// report: the service stays at the version the state of the rollout names, and the next line starts there (decision of
/// the orchestrator, 22.12.2026). A red run writes its line from A3 on, and the own state when the core changed it (the
/// used id once A10 started the installer, section 7.4); a state that cannot be written is `anker.intern`. The chain lies in `rueckmeldung/protokoll` (root 0755, files 0644), where the service reads the
/// running version (section 8.6). The exit.
#[must_use]
pub fn nach_dem_lauf(
    orte: &Orte,
    vorher: Option<&Ausroller>,
    e: &ausroller::Ergebnis,
    jetzt_ms: u64,
) -> u8 {
    let ordner = orte.pfad(orte::ausroller(orte.system()));
    let rueck = orte.pfad(orte::rueckmeldung(orte.system()));
    let protokoll = rueck.join(orte::AUSROLLEN_KETTE);
    let kette_schreiben = || {
        ordner_offen_sichern(&rueck, orte.root_uid()).is_ok()
            && ordner_offen_sichern(&protokoll, orte.root_uid()).is_ok()
            && kette(&protokoll, "ausrollen", 0o644, jetzt_ms, &e.zeilen)
    };
    let zustand_schreiben =
        |z: &Ausroller| json_schreiben(&ordner, orte::AUSROLLER_ZUSTAND, z, 0o600);
    let Some(nachher) = e.zustand.as_ref() else {
        if !e.zeilen.is_empty() {
            kette_schreiben();
        }
        return ende(e.code.unwrap_or(Code::Intern));
    };
    if e.exit != 0 {
        let geschrieben = Some(nachher) == vorher || zustand_schreiben(nachher);
        if !e.zeilen.is_empty() {
            kette_schreiben();
        }
        let code = if geschrieben { e.code } else { None };
        return ende(code.unwrap_or(Code::Intern));
    }
    // the report in its own folder, never in the folder the unit watches (section 8.4, OPEN 26), and only after its
    // line: the service checks the report against the chain (section 8.6). The line only after the state: a line the
    // state does not know makes the next one start at the wrong version (`reihenfolge`)
    let gemeldet = zustand_schreiben(nachher)
        && kette_schreiben()
        && json_schreiben(&rueck, orte::STAND, &nachher.rueckmeldung(), 0o644);
    if gemeldet { 0 } else { ende(Code::Intern) }
}

// ------------------------------------------------------------------ client

/// The platform of the client.
pub struct ClientUnix {
    /// Accounts, rights and files.
    pub u: Unix,
    strom: Option<UnixStream>,
}

impl Konten for ClientUnix {
    fn art(&self, name: &str) -> KontoArt {
        self.u.art(name)
    }
    fn frei(&self, name: &str) -> bool {
        self.u.frei(name)
    }
}

impl Ablage for ClientUnix {
    fn system(&self) -> System {
        self.u.system()
    }
    fn rechte(&self, pfad: &str) -> Option<Rechte> {
        self.u.rechte(pfad)
    }
    fn lies(&self, pfad: &str, grenze: usize) -> Option<Vec<u8>> {
        self.u.lies(pfad, grenze)
    }
}

impl client::Plattform for ClientUnix {
    fn verbinden(&mut self) -> Option<String> {
        let pfad = self.u.orte.pfad(orte::endpunkt(self.u.orte.system()));
        let (strom, uid) = endpunkt::verbinden(&pfad)?;
        self.strom = Some(strom);
        // a server the kernel does not measure has no account: not genuine
        Some(uid.map_or_else(String::new, name_von_uid))
    }

    fn senden(&mut self, zeile: &str) -> Option<Vec<u8>> {
        let strom = self.strom.as_ref()?;
        endpunkt::schreiben(strom, zeile.as_bytes(), SCHREIBFRIST).ok()?;
        match Leser::default().zeile(strom, ANTWORTFRIST) {
            Gelesen::Zeile(z) => Some(z),
            Gelesen::ZuGross(_) | Gelesen::Ende => None,
        }
    }
}

/// `werkbank-freigabe`: the answer on stdout, the code of a refusal on stderr.
#[must_use]
pub fn freigabe(argumente: &[OsString]) -> ExitCode {
    ExitCode::from(freigabe_unter(&Orte::fest(), argumente))
}

/// [`freigabe`] at the places `orte` (test seam: the program calls it with [`Orte::fest`]).
#[must_use]
#[allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "the answer on stdout, the code on stderr (section 8.5)"
)]
fn freigabe_unter(orte: &Orte, argumente: &[OsString]) -> u8 {
    let mut p = ClientUnix {
        u: Unix { orte: orte.clone() },
        strom: None,
    };
    let e = client::client(&mut p, argumente);
    if let Some(a) = &e.antwort {
        println!("{a}");
    }
    if let Some(c) = &e.code {
        eprintln!("{c}");
    }
    e.exit
}

#[cfg(test)]
mod tests;

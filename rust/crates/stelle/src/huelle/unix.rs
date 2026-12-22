//! The shell around the core, Unix side (contract 6, sections 13 and 14): the installation configuration with the folder of the
//! sockets, the own files checked on the descriptor, the loading of everything the point needs, one `peerkanal` channel per kind
//! of caller with a Unix socket, and the whole start.
//!
//! SECURITY: the kind of a caller is the kind of the channel on which `peerkanal` accepted it after checking its identity
//! against `erlaubt` of that kind; never a field of a frame. A channel that cannot be set up stops the whole point.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;

use peerkanal::{Annahme, Erlaubnis, Kennung, Server, ServerVorgabe, SocketModus, UnixOrt};
use serde_json::{Map, Value, json};

use super::{
    KANAELE, KANAL_BRAIN_MENSCH, KANAL_KONSOLE, Nachricht, RAHMEN_FRIST, Stelle, jetzt_ms,
    personen, pflegen_beim_start, schleife, verbindung_bedienen_als, vorgabe,
};
use crate::modellklassen::Unlesbar;
use crate::{Aufrufer, Code, EinsichtRegeln, PrueferH1, Rollen, form, laden};

/// The installation configuration (section 14.1, point 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Konfig {
    /// The folder of the sockets (0700, of the account of the point).
    pub ordner: PathBuf,
    /// The permissions per kind, in the order of [`KANAELE`].
    pub erlaubt: [Vec<Erlaubnis>; 3],
    /// The permissions of `brain_mensch` (the uid of the own service account of `braind`), or `None` without the key: then
    /// there is no channel of this kind ([`KANAL_BRAIN_MENSCH`]).
    pub brain_mensch: Option<Vec<Erlaubnis>>,
    /// The own folder of the channel of `brain_mensch` and the group of the service account of `braind` (section 14.1,
    /// point 3a, addenda 17.12.2026 and 18.12.2026): the folder belongs to the account of the point and has this group, in
    /// the form of the system that `peerkanal` checks (`ordner_gruppe`): mode 2710 under Linux, 0750 under macOS (no setgid
    /// bit there); the socket is 0660. Under macOS the group is never one every account is in (12, 20, 61); `peerkanal`
    /// refuses it at the start. `None` without the key: the channel lies in `ordner` like the three others (0700,
    /// reachable only by the account of the point).
    pub brain_mensch_ort: Option<(PathBuf, u32)>,
    /// The permissions of `konsole` (the accounts of the persons who look through `wb protokoll`; version 2, section 4.6,
    /// addendum 18.12.2026), or `None` without the key: then there is no channel of this kind ([`KANAL_KONSOLE`]).
    pub konsole: Option<Vec<Erlaubnis>>,
    /// The own folder of the channel of `konsole` and the group of the persons (form and modes as `brain_mensch_ort`). `None`
    /// without the key: the channel lies in `ordner` and only the account of the point reaches it.
    pub konsole_ort: Option<(PathBuf, u32)>,
    /// The settings file of contract 2.
    pub einstellungen: PathBuf,
    /// The key file of the checker `h1` (32 bytes, 0600) for every operation of `mensch`.
    pub schluessel_h1: PathBuf,
    /// The own key file of `brain_mensch` for the challenge `mcp.handeln` (32 bytes, 0600; addendum 17.12.2026 of section 14.1,
    /// point 3b). `braind` holds a copy of this key, never of `schluessel_h1`. `None` without the key: every `mcp.anfragen` of
    /// `brain_mensch` is refused.
    pub schluessel_h1_bm: Option<PathBuf>,
    /// The own key file of the slips for the holder (section 20: 32 bytes of Ed25519 seed, 0600). `None` without the key:
    /// `mcp.einloesen` carries no slip.
    pub schluessel_schein: Option<PathBuf>,
    /// The folder of the chain.
    pub protokoll: PathBuf,
    /// The folder of the store of contract 9.
    pub personenbezug: PathBuf,
    /// The default of the admins for workers (root's file).
    pub vorgabe: PathBuf,
    /// The company default for stage 16a (section 4, "Stufe 16a an der Stelle"); `None` without the key: then there is no
    /// entry of `modellklassen` and the safe default holds.
    pub firmenvorgabe: Option<PathBuf>,
}

fn pfad(o: &Map<String, Value>, k: &str) -> Option<PathBuf> {
    let t = o.get(k)?.as_str()?;
    let p = PathBuf::from(t);
    (p.is_absolute() && !t.contains('\0')).then_some(p)
}

fn erlaubnisse(wert: &Value) -> Option<Vec<Erlaubnis>> {
    let liste = wert.as_array().filter(|l| (1..=64).contains(&l.len()))?;
    liste
        .iter()
        .map(|e| {
            let e = e.as_object().filter(|e| e.len() == 1)?;
            let uid = u32::try_from(e.get("uid")?.as_u64()?).ok()?;
            Some(Erlaubnis::Unix { uid, gid: None })
        })
        .collect()
}

/// The uid of a permission of Unix.
fn uid_von(e: &Erlaubnis) -> Option<u32> {
    if let Erlaubnis::Unix { uid, .. } = e {
        Some(*uid)
    } else {
        None
    }
}

/// The key `brain_mensch_ort`: `{"ordner": "/abs", "gruppe": <gid>}`, exactly these two fields, a gid of `peerkanal` other
/// than 0 (1 to 4294967294; the group holds only the account of `braind`); the folder differs from `ordner`.
fn brain_mensch_ort(wert: &Value, ordner: &Path) -> Option<(PathBuf, u32)> {
    let o = wert.as_object().filter(|o| o.len() == 2)?;
    let pfad = pfad(o, "ordner").filter(|p| p != ordner)?;
    let gruppe = u32::try_from(o.get("gruppe")?.as_u64()?)
        .ok()
        .filter(|g| *g != 0 && *g < u32::MAX)?;
    Some((pfad, gruppe))
}

/// Reads the configuration strictly: exactly these keys, and `firmenvorgabe`, `brain_mensch_ort`, `schluessel_h1_bm` and
/// `konsole_ort` as the optional keys, absolute paths, 1 to 64 permissions `{"uid": n}` per kind. In `erlaubt` the keys
/// `brain_mensch` and `konsole` are optional; the uid of `brain_mensch` must differ from every uid of `kern`, `hub`, `mensch`
/// and `konsole`, else one account would reach both ways and pass by the separation through `bm-` (the person of `konsole` is
/// also kept under `bm-<account>`). `brain_mensch_ort` and `schluessel_h1_bm` are allowed only together with
/// `erlaubt.brain_mensch`, `konsole_ort` only with `erlaubt.konsole` and in another folder than `brain_mensch_ort`;
/// `schluessel_h1_bm` is another path than `schluessel_h1`.
///
/// # Errors
/// `konfig_ungueltig` for any other form.
pub fn konfig_lesen(bytes: &[u8]) -> Result<Konfig, &'static str> {
    const FEHLER: &str = "konfig_ungueltig";
    let o = form::objekt_lesen(bytes).ok_or(FEHLER)?;
    let firmenvorgabe = match o.get("firmenvorgabe") {
        None => None,
        Some(_) => Some(pfad(&o, "firmenvorgabe").ok_or(FEHLER)?),
    };
    let schluessel = [
        "einstellungen",
        "erlaubt",
        "fassung",
        "ordner",
        "personenbezug",
        "protokoll",
        "schluessel_h1",
        "vorgabe",
    ];
    let ort = o.get("brain_mensch_ort");
    let bm = o.get("schluessel_h1_bm");
    let konsole_ort = o.get("konsole_ort");
    let schein = o.get("schluessel_schein");
    if o.len()
        != schluessel.len()
            + usize::from(firmenvorgabe.is_some())
            + usize::from(ort.is_some())
            + usize::from(bm.is_some())
            + usize::from(konsole_ort.is_some())
            + usize::from(schein.is_some())
        || !schluessel.iter().all(|k| o.contains_key(*k))
        || o["fassung"] != json!(1)
    {
        return Err(FEHLER);
    }
    let e = o["erlaubt"]
        .as_object()
        .filter(|e| {
            e.keys()
                .all(|k| ["kern", "hub", "mensch", "brain_mensch", "konsole"].contains(&k.as_str()))
        })
        .ok_or(FEHLER)?;
    let je = |k: &str| e.get(k).and_then(erlaubnisse).ok_or(FEHLER);
    let erlaubt = [je("kern")?, je("hub")?, je("mensch")?];
    let brain_mensch = match e.get("brain_mensch") {
        None => None,
        Some(_) => Some(je("brain_mensch")?),
    };
    let konsole = match e.get("konsole") {
        None => None,
        Some(_) => Some(je("konsole")?),
    };
    let andere: Vec<Option<u32>> = erlaubt
        .iter()
        .chain(konsole.iter())
        .flatten()
        .map(uid_von)
        .collect();
    if brain_mensch
        .iter()
        .flatten()
        .any(|b| andere.contains(&uid_von(b)))
    {
        return Err(FEHLER);
    }
    let ordner = pfad(&o, "ordner").ok_or(FEHLER)?;
    let bm_ort = match ort {
        None => None,
        Some(_) if brain_mensch.is_none() => return Err(FEHLER),
        Some(w) => Some(brain_mensch_ort(w, &ordner).ok_or(FEHLER)?),
    };
    let konsole_ort = match konsole_ort {
        None => None,
        Some(_) if konsole.is_none() => return Err(FEHLER),
        Some(w) => Some(
            brain_mensch_ort(w, &ordner)
                .filter(|(p, _)| bm_ort.as_ref().is_none_or(|(b, _)| b != p))
                .ok_or(FEHLER)?,
        ),
    };
    if bm.is_some() && brain_mensch.is_none() {
        return Err(FEHLER);
    }
    let (schluessel_h1, schluessel_h1_bm, schluessel_schein) =
        schluesselpfade(&o, bm.is_some(), schein.is_some()).ok_or(FEHLER)?;
    Ok(Konfig {
        ordner,
        erlaubt,
        brain_mensch,
        brain_mensch_ort: bm_ort,
        konsole,
        konsole_ort,
        einstellungen: pfad(&o, "einstellungen").ok_or(FEHLER)?,
        schluessel_h1,
        schluessel_h1_bm,
        schluessel_schein,
        protokoll: pfad(&o, "protokoll").ok_or(FEHLER)?,
        personenbezug: pfad(&o, "personenbezug").ok_or(FEHLER)?,
        vorgabe: pfad(&o, "vorgabe").ok_or(FEHLER)?,
        firmenvorgabe,
    })
}

/// The paths of the key files: `schluessel_h1`, the optional `schluessel_h1_bm` (another path than `schluessel_h1`) and the
/// optional `schluessel_schein` (section 20: an own file, never one of the keys `h1`). `None` for any path out of form.
fn schluesselpfade(
    o: &Map<String, Value>,
    mit_bm: bool,
    mit_schein: bool,
) -> Option<(PathBuf, Option<PathBuf>, Option<PathBuf>)> {
    let h1 = pfad(o, "schluessel_h1")?;
    let bm = if mit_bm {
        Some(pfad(o, "schluessel_h1_bm").filter(|p| *p != h1)?)
    } else {
        None
    };
    let schein = if mit_schein {
        Some(pfad(o, "schluessel_schein").filter(|p| *p != h1 && bm.as_ref() != Some(p))?)
    } else {
        None
    };
    Some((h1, bm, schein))
}

/// A file of the own user: read only, no link followed, closed on `exec`.
const EIGENE_DATEI: rustix::fs::OFlags = rustix::fs::OFlags::RDONLY
    .union(rustix::fs::OFlags::NOFOLLOW)
    .union(rustix::fs::OFlags::CLOEXEC);

/// Reads a small file of the own user that is closed to the group and others (the key of `h1`, the settings).
pub(super) fn eigene_datei(pfad: &Path, max: usize) -> Result<Vec<u8>, &'static str> {
    use rustix::fs::{CWD, FileType, Mode, fstat, openat};
    let fd = openat(CWD, pfad, EIGENE_DATEI, Mode::empty()).map_err(|_| "datei_unsicher")?;
    let st = fstat(&fd).map_err(|_| "datei_unsicher")?;
    let euid = rustix::process::geteuid().as_raw();
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
        || st.st_uid != euid
        || st.st_mode & 0o077 != 0
    {
        return Err("datei_unsicher");
    }
    let mut bytes = Vec::new();
    std::fs::File::from(fd)
        .take(u64::try_from(max).map_err(|_| "datei_unsicher")? + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "datei_unsicher")?;
    if bytes.len() > max {
        return Err("datei_unsicher");
    }
    Ok(bytes)
}

/// The key of `h1` for the service of the human (addendum of contract `dienst`, channel to the point, point 4): a regular file of
/// the own user with the mode exactly 0600 and exactly 32 bytes, opened without following a link and checked on the descriptor.
///
/// # Errors
/// `schluessel_fehlt` for every other file and every failure.
pub fn schluessel_lesen(pfad: &Path) -> Result<[u8; 32], &'static str> {
    use rustix::fs::{CWD, FileType, Mode, fstat, openat};
    const FEHLT: &str = "schluessel_fehlt";
    let fd = openat(CWD, pfad, EIGENE_DATEI, Mode::empty()).map_err(|_| FEHLT)?;
    let st = fstat(&fd).map_err(|_| FEHLT)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile
        || st.st_uid != rustix::process::geteuid().as_raw()
        || st.st_mode & 0o7777 != 0o600
    {
        return Err(FEHLT);
    }
    let mut bytes = Vec::new();
    std::fs::File::from(fd)
        .take(33)
        .read_to_end(&mut bytes)
        .map_err(|_| FEHLT)?;
    <[u8; 32]>::try_from(bytes.as_slice()).map_err(|_| FEHLT)
}

/// The bytes of the configuration and whether it is protected (section 4, "Stufe 16a an der Stelle"): protected only if it
/// passes the reader of the default of the admins ([`vorgabe::lesen`]: owner and every folder up to `/` checked on
/// descriptors). Only such a configuration may name the company default; any other is read as before, and its key
/// `firmenvorgabe` then blocks every start with a customer. `None` if the file cannot be read at all.
#[must_use]
pub fn konfig_einlesen(pfad: &Path, zweiter: Option<u32>) -> Option<(Vec<u8>, bool)> {
    match vorgabe::lesen(pfad, zweiter) {
        Some(b) => Some((b, true)),
        None => std::fs::read(pfad).ok().map(|b| (b, false)),
    }
}

/// The entries of `modellklassen` for stage 16a (section 4, "Stufe 16a an der Stelle"), the level `firma` alone:
/// - without the key `firmenvorgabe` no entry (`Ok` with an empty list, the safe default);
/// - with the key only from a configuration that is as protected as the default of the admins (`konfig_geschuetzt`, see
///   [`laufen`]); a path from a weaker file is `Err` (a foreign source);
/// - the company default itself read by `vorgabe_leser::pruefen` with the owner of the service: the helper user and the
///   parents up to `/` in a delivered build (`zweiter` `None`), the own user without the parents in a test build;
/// - every failure of the reader, of the form or of a value is `Err`: then every start with a customer is blocked.
///
/// # Errors
/// [`crate::modellklassen::Unlesbar`] as above.
pub fn modellklassen_laden(
    k: &Konfig,
    konfig_geschuetzt: bool,
    klassen: &[String],
    zweiter: Option<u32>,
) -> crate::modellklassen::Eintraege {
    let Some(pfad) = &k.firmenvorgabe else {
        return Ok(Vec::new());
    };
    if !konfig_geschuetzt {
        return Err(Unlesbar);
    }
    let text = pfad.to_str().ok_or(Unlesbar)?;
    let eigner = zweiter.map_or_else(
        vorgabe_leser::Eigner::helfer,
        vorgabe_leser::Eigner::pruefmodus,
    );
    let geladen = vorgabe_leser::pruefen(text, eigner).map_err(|_| Unlesbar)?;
    crate::modellklassen::der_firma(&geladen, klassen)
}

/// The route releases per account for stage 16b (section 4, "Stufe 16b an der Stelle"), read like [`modellklassen_laden`]:
/// without the key `firmenvorgabe` there is no field (`Ok(None)`, every route free); an unprotected configuration or a company
/// default that fails the reader is `Err` (every start blocked); a company default without `routenfreigaben` is `Ok(None)`;
/// with the field the decision reads the file of the identity service next to it again at each start, with the same owner
/// (`vorgabe_leser::identitaet_lesen`; missing or failing the check: no group counts), and only when the company default maps
/// groups (`identitaet.datei` true).
pub fn routenfreigaben_laden(
    k: &Konfig,
    konfig_geschuetzt: bool,
    zweiter: Option<u32>,
) -> crate::routenfreigaben::Stand {
    let Some(pfad) = &k.firmenvorgabe else {
        return Ok(None);
    };
    if !konfig_geschuetzt {
        return Err(Unlesbar);
    }
    let text = pfad.to_str().ok_or(Unlesbar)?;
    let eigner = || {
        zweiter.map_or_else(
            vorgabe_leser::Eigner::helfer,
            vorgabe_leser::Eigner::pruefmodus,
        )
    };
    let vorgabe = vorgabe_leser::pruefen(text, eigner()).map_err(|_| Unlesbar)?;
    if vorgabe.routenfreigaben.is_none() {
        return Ok(None);
    }
    let identitaet: Option<crate::routenfreigaben::Leser> = vorgabe.identitaet.as_ref().map(|_| {
        let pfad = text.to_owned();
        let leser: crate::routenfreigaben::Leser = Arc::new(move || {
            let eigner = zweiter.map_or_else(
                vorgabe_leser::Eigner::helfer,
                vorgabe_leser::Eigner::pruefmodus,
            );
            vorgabe_leser::identitaet_lesen(&pfad, eigner)
        });
        leser
    });
    Ok(Some(Box::new(crate::routenfreigaben::Regeln {
        vorgabe,
        identitaet,
    })))
}

/// Loads everything the point needs before a channel opens: settings, key, store, rules, entries of `modellklassen`, chain.
/// Any failure stops the start (fail closed); the missing or unsafe default of the admins does not, then every
/// `worker.anfordern` is refused; nor does a missing or unsafe company default, then every start with a customer is blocked
/// ([`modellklassen_laden`]). `konfig_geschuetzt` says whether the configuration passed the reader of the default.
///
/// # Errors
/// The code of the first failing part.
pub fn laden_aus(
    k: &Konfig,
    konfig_geschuetzt: bool,
    zufall: personen::Zufall,
    zweiter: Option<u32>,
) -> Result<Stelle, &'static str> {
    let jetzt = jetzt_ms();
    let einstellungen = eigene_datei(&k.einstellungen, 1_048_576)?;
    let schluessel: [u8; 32] = eigene_datei(&k.schluessel_h1, 32)?
        .try_into()
        .map_err(|_| "schluessel_ungueltig")?;
    // the own key of `brain_mensch` (section 14.1, point 3b): read like the first one, and never the same key
    let schluessel_bm: Option<[u8; 32]> = match &k.schluessel_h1_bm {
        None => None,
        Some(p) => Some(
            eigene_datei(p, 32)?
                .try_into()
                .ok()
                .filter(|b| *b != schluessel)
                .ok_or("schluessel_ungueltig")?,
        ),
    };
    // section 20: the seed of the slips, read like the key `h1` and never the same bytes; the salt of `einmal` comes from the
    // randomness of the system, anew at each start
    let schein = match &k.schluessel_schein {
        None => None,
        Some(p) => {
            let samen: [u8; 32] = eigene_datei(p, 32)?
                .try_into()
                .ok()
                .filter(|b| *b != schluessel && Some(*b) != schluessel_bm)
                .ok_or("schluessel_ungueltig")?;
            let salz = personen::zufall_des_systems()().ok_or("schluessel_ungueltig")?;
            Some(crate::Scheinschluessel::neu(samen, salz))
        }
    };
    let speicher = personen::Speicher::oeffnen(&k.personenbezug, zufall, jetzt)?;
    let regeln = vorgabe::lesen(&k.vorgabe, zweiter).and_then(|b| crate::worker_regeln_lesen(&b));
    let mut z =
        laden(&einstellungen, jetzt, Box::new(PrueferH1::neu(schluessel))).map_err(Code::code)?;
    if let Some(b) = schluessel_bm {
        z = z.mit_pruefer_bm(Box::new(PrueferH1::neu(b)));
    }
    if let Some(s) = schein {
        z = z.mit_schein(s);
    }
    // the roles of the company file (version 2, section 2, B09): from the settings file just read, which `eigene_datei` has
    // checked on its descriptor (owner the account of the point, closed to the group and others); no other source gives a role
    let rollen = Rollen::aus_einstellungen(&z.einstellungen().datei);
    let z = z
        .mit_personen(Arc::new(speicher))
        .mit_worker_regeln(regeln)
        .mit_rollen(rollen)
        .mit_einsicht(einsicht_laden(k, konfig_geschuetzt, zweiter));
    let eintraege = modellklassen_laden(
        k,
        konfig_geschuetzt,
        z.einstellungen().datei.klassen(),
        zweiter,
    );
    // the retention of the chain (contract 5, section 5.8): pruned before the check, then once a day by the clock
    let tage = aufbewahrung_laden(k, konfig_geschuetzt, zweiter);
    let z = z.mit_routenfreigaben(routenfreigaben_laden(k, konfig_geschuetzt, zweiter));
    let heute = pflegen_beim_start(&k.protokoll, tage, jetzt);
    Ok(Stelle::neu(z.mit_modellklassen(eintraege), &k.protokoll)?.mit_aufbewahrung(tage, heute))
}

/// The retention of the chain in days (`protokoll.aufbewahrung_tage`, contract `regelebenen` 15.1.3) from the company default
/// that the configuration names, read like [`modellklassen_laden`]:
/// - without the key `firmenvorgabe` the default 365;
/// - with the key from a weaker configuration, or with a company default that cannot be read, 0: nothing is deleted (a deletion
///   only on a value of the admins; the chain stays, it does not get lost);
/// - the value of the level `firma` in `werte`, or 365 when it has none; a value outside 0 to 36500 is 0.
#[must_use]
pub fn aufbewahrung_laden(k: &Konfig, konfig_geschuetzt: bool, zweiter: Option<u32>) -> i64 {
    use regelebenen::katalog::{AUFBEWAHRUNG_VORGABE, PROTOKOLL_AUFBEWAHRUNG};
    let Some(pfad) = &k.firmenvorgabe else {
        return AUFBEWAHRUNG_VORGABE;
    };
    if !konfig_geschuetzt {
        return 0;
    }
    let Some(text) = pfad.to_str() else {
        return 0;
    };
    let eigner = zweiter.map_or_else(
        vorgabe_leser::Eigner::helfer,
        vorgabe_leser::Eigner::pruefmodus,
    );
    let Ok(geladen) = vorgabe_leser::pruefen(text, eigner) else {
        return 0;
    };
    super::aufbewahrung_wert(geladen.werte.get(PROTOKOLL_AUFBEWAHRUNG))
}

/// The settings of a look (`einsicht.regel`, `einsicht.zwecke`, `einsicht.antrag_frist_ms`; contract `regelebenen` 15.1.4) from
/// the company default that the configuration names, read like [`aufbewahrung_laden`]. Without the key `firmenvorgabe`, with the
/// key from a weaker configuration, or with a company default that cannot be read: the defaults of the contract
/// (`rolle-vier-augen`, `pruefung`/`vorfall`/`auskunft`, 600000). A value the catalogue refuses keeps its default.
#[must_use]
pub fn einsicht_laden(k: &Konfig, konfig_geschuetzt: bool, zweiter: Option<u32>) -> EinsichtRegeln {
    let Some(pfad) = k.firmenvorgabe.as_ref().filter(|_| konfig_geschuetzt) else {
        return EinsichtRegeln::default();
    };
    let Some(text) = pfad.to_str() else {
        return EinsichtRegeln::default();
    };
    let eigner = zweiter.map_or_else(
        vorgabe_leser::Eigner::helfer,
        vorgabe_leser::Eigner::pruefmodus,
    );
    match vorgabe_leser::pruefen(text, eigner) {
        Ok(geladen) => EinsichtRegeln::aus_werten(&geladen.werte),
        Err(_) => EinsichtRegeln::default(),
    }
}

/// The account name of a uid through `getpwuid_r` (NSS, so accounts of LDAP count too), or `None`. It only keys the store of
/// contract 9 for the kind `konsole` and never goes into a line or an answer.
#[must_use]
pub fn konto_name(uid: u32) -> Option<String> {
    let benutzer = nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(uid)).ok()??;
    (!benutzer.name.is_empty()).then_some(benutzer.name)
}

/// Sets up the three channels, with the key `brain_mensch` the channel of that kind (section 14.1, points 1a and 3) and with the
/// key `konsole` the channel of the console (version 2, section 4.6). Any failure
/// stops the start.
///
/// # Errors
/// The code of `peerkanal` (`pk.ordner_rechte`, `pk.name_belegt`, …).
pub fn kanaele_anlegen(k: &Konfig) -> Result<Vec<(Aufrufer, Server)>, &'static str> {
    // the folder, its group (`None`: 0700 of the point) and the mode of the socket per channel
    type Ort<'a> = (&'a Path, Option<u32>, SocketModus);
    let mut server = Vec::new();
    let gemeinsam: Ort<'_> = (&k.ordner, None, SocketModus::M0600);
    let mut kanaele: Vec<(Aufrufer, &'static str, &Vec<Erlaubnis>, Ort<'_>)> = KANAELE
        .iter()
        .zip(k.erlaubt.iter())
        .map(|((art, name), erlaubt)| (*art, *name, erlaubt, gemeinsam))
        .collect();
    if let Some(erlaubt) = &k.brain_mensch {
        // section 14.1, point 3a: the own folder with the group of `braind` (2710 under Linux, 0750 under macOS), the socket 0660
        let ort = match &k.brain_mensch_ort {
            Some((ordner, gruppe)) => (ordner.as_path(), Some(*gruppe), SocketModus::M0660),
            None => gemeinsam,
        };
        kanaele.push((KANAL_BRAIN_MENSCH.0, KANAL_BRAIN_MENSCH.1, erlaubt, ort));
    }
    if let Some(erlaubt) = &k.konsole {
        // version 2, section 4.6: the persons reach the channel through their group (folder 2710, socket 0660)
        let ort = match &k.konsole_ort {
            Some((ordner, gruppe)) => (ordner.as_path(), Some(*gruppe), SocketModus::M0660),
            None => gemeinsam,
        };
        kanaele.push((KANAL_KONSOLE.0, KANAL_KONSOLE.1, erlaubt, ort));
    }
    for (art, name, erlaubt, (ordner, gruppe, modus)) in kanaele {
        let kanal = Kennung::neu(name).map_err(|f| f.code.als_str())?;
        let mut v = ServerVorgabe::neu(kanal, erlaubt.clone(), 8);
        v.prozess_pflicht = true;
        v.unix = Some(UnixOrt {
            ordner: ordner.to_path_buf(),
            modus,
        });
        v.ordner_gruppe = gruppe;
        let mut s = Server::anlegen(v).map_err(|f| f.code.als_str())?;
        let kanalname = name;
        // the event without identity: kind of the channel, code and reason of `peerkanal` (section 14.1, point 4)
        s.bei_abweisung(move |e| {
            #[allow(
                clippy::print_stderr,
                reason = "the operating log of the point is stderr (section 13.3)"
            )]
            {
                eprintln!(
                    "werkbank-stelle: {kanalname} abgewiesen: {} {}",
                    e.code().als_str(),
                    e.grund.als_text()
                );
            }
        });
        server.push((art, s));
    }
    Ok(server)
}

/// Accepts connections of one channel for ever, each confirmed at once (the hook decides nothing more, section 14.1
/// point 4) and served in its own thread.
pub fn annehmen_schleife(server: &Server, aufrufer: Aufrufer, schleife: &mpsc::Sender<Nachricht>) {
    loop {
        let Ok(annahme) = server.annehmen() else {
            continue;
        };
        let Annahme::Vorlaeufig(v) = annahme else {
            continue;
        };
        let Ok(mut verbindung) = v.bestaetigen() else {
            continue;
        };
        verbindung.lesefrist(Some(RAHMEN_FRIST));
        // the person of `konsole` is the account of the measured uid (version 2, section 4.6); every other kind has none
        let konto = if aufrufer == Aufrufer::Konsole {
            verbindung.peer().uid.and_then(konto_name)
        } else {
            None
        };
        let schleife = schleife.clone();
        std::thread::spawn(move || {
            verbindung_bedienen_als(verbindung, aufrufer, konto.as_deref(), &schleife);
        });
    }
}

/// The whole start: configuration, loading, channels, loop. Returns only on a failure of the start, with its exit code
/// (78 configuration, 74 a channel) and reason.
#[must_use]
pub fn laufen(konfig_pfad: &Path, zweiter: Option<u32>) -> (u8, &'static str) {
    let Some((bytes, geschuetzt)) = konfig_einlesen(konfig_pfad, zweiter) else {
        return (78, "konfig_unlesbar");
    };
    let k = match konfig_lesen(&bytes) {
        Ok(k) => k,
        Err(g) => return (78, g),
    };
    let stelle = match laden_aus(&k, geschuetzt, personen::zufall_des_systems(), zweiter) {
        Ok(s) => s,
        Err(g) => return (78, g),
    };
    let server = match kanaele_anlegen(&k) {
        Ok(s) => s,
        Err(g) => return (74, g),
    };
    let (tx, rx) = mpsc::channel();
    for (art, s) in server {
        let s = Arc::new(s);
        let tx = tx.clone();
        std::thread::spawn(move || annehmen_schleife(&s, art, &tx));
    }
    drop(tx);
    schleife(stelle, &rx);
    (70, "schleife_beendet")
}

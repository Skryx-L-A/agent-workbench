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
    KANAELE, Nachricht, RAHMEN_FRIST, Stelle, jetzt_ms, personen, schleife, verbindung_bedienen,
    vorgabe,
};
use crate::modellklassen::Unlesbar;
use crate::{Aufrufer, Code, PrueferH1, form, laden};

/// The installation configuration (section 14.1, point 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Konfig {
    /// The folder of the sockets (0700, of the account of the point).
    pub ordner: PathBuf,
    /// The permissions per kind, in the order of [`KANAELE`].
    pub erlaubt: [Vec<Erlaubnis>; 3],
    /// The settings file of contract 2.
    pub einstellungen: PathBuf,
    /// The key file of the checker `h1` (32 bytes, 0600).
    pub schluessel_h1: PathBuf,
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

/// Reads the configuration strictly: exactly these keys, and `firmenvorgabe` as the one optional key, absolute paths, 1 to 64
/// permissions `{"uid": n}` per kind.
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
    if o.len() != schluessel.len() + usize::from(firmenvorgabe.is_some())
        || !schluessel.iter().all(|k| o.contains_key(*k))
        || o["fassung"] != json!(1)
    {
        return Err(FEHLER);
    }
    let e = o["erlaubt"]
        .as_object()
        .filter(|e| e.len() == 3)
        .ok_or(FEHLER)?;
    let je = |k: &str| e.get(k).and_then(erlaubnisse).ok_or(FEHLER);
    Ok(Konfig {
        ordner: pfad(&o, "ordner").ok_or(FEHLER)?,
        erlaubt: [je("kern")?, je("hub")?, je("mensch")?],
        einstellungen: pfad(&o, "einstellungen").ok_or(FEHLER)?,
        schluessel_h1: pfad(&o, "schluessel_h1").ok_or(FEHLER)?,
        protokoll: pfad(&o, "protokoll").ok_or(FEHLER)?,
        personenbezug: pfad(&o, "personenbezug").ok_or(FEHLER)?,
        vorgabe: pfad(&o, "vorgabe").ok_or(FEHLER)?,
        firmenvorgabe,
    })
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
    let speicher = personen::Speicher::oeffnen(&k.personenbezug, zufall, jetzt)?;
    let regeln = vorgabe::lesen(&k.vorgabe, zweiter).and_then(|b| crate::worker_regeln_lesen(&b));
    let z = laden(&einstellungen, jetzt, Box::new(PrueferH1::neu(schluessel)))
        .map_err(Code::code)?
        .mit_personen(Arc::new(speicher))
        .mit_worker_regeln(regeln);
    let eintraege = modellklassen_laden(
        k,
        konfig_geschuetzt,
        z.einstellungen().datei.klassen(),
        zweiter,
    );
    Stelle::neu(z.mit_modellklassen(eintraege), &k.protokoll)
}

/// Sets up the three channels (section 14.1, point 3). Any failure stops the start.
///
/// # Errors
/// The code of `peerkanal` (`pk.ordner_rechte`, `pk.name_belegt`, …).
pub fn kanaele_anlegen(k: &Konfig) -> Result<Vec<(Aufrufer, Server)>, &'static str> {
    let mut server = Vec::new();
    for ((art, name), erlaubt) in KANAELE.iter().zip(k.erlaubt.iter()) {
        let kanal = Kennung::neu(name).map_err(|f| f.code.als_str())?;
        let mut v = ServerVorgabe::neu(kanal, erlaubt.clone(), 8);
        v.prozess_pflicht = true;
        v.unix = Some(UnixOrt {
            ordner: k.ordner.clone(),
            modus: SocketModus::M0600,
        });
        let mut s = Server::anlegen(v).map_err(|f| f.code.als_str())?;
        let kanalname = *name;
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
        server.push((*art, s));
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
        let schleife = schleife.clone();
        std::thread::spawn(move || verbindung_bedienen(verbindung, aufrufer, &schleife));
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

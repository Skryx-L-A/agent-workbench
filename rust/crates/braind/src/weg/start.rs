//! Part a: the start of the program (contract `braind`, section 10): the call, the shield against core images, the
//! configuration, the settings, the lock file and the listener, and the reload of the settings when a file changes.

use std::fs::{File, OpenOptions};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};

use crate::http::server::{Halt, ist_loopback, laufen};
use crate::schreiben::Stelle;
use crate::typen::Hinweis;
use crate::weg::Rahmen;
use crate::weg::formen::schluessel_ok;
use crate::weg::protokoll::Kette;
use crate::{
    Betrieb, Chat, Dienst, Konfig, Lage, Modellziel, Rechte, Schreibweg, Startfehler, Suche,
};

/// The address without `--adresse`.
pub const ADRESSE_VORGABE: &str = "127.0.0.1:8470";

/// The name of the lock file in the folder of the log (section 10.4).
pub const SPERRE: &str = "braind.sperre";

/// The seconds between two looks at the files of the settings.
const BEOBACHTEN_S: u64 = 2;

/// The call of the program (section 10.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Optionen {
    /// `--konfig`.
    pub konfig: PathBuf,
    /// `--einstellungen`.
    pub einstellungen: PathBuf,
    /// `--protokoll`.
    pub protokoll: PathBuf,
    /// `--adresse`, on the loopback.
    pub adresse: SocketAddr,
}

/// Reads the arguments after the program name: every option exactly once, as two arguments.
///
/// # Errors
///
/// [`Startfehler::Aufruf`] for an option that is missing, doubled or unknown, an option without a value, and an address
/// that is no loopback address with a port.
pub fn optionen(args: &[String]) -> Result<Optionen, Startfehler> {
    let (mut konfig, mut einstellungen, mut protokoll, mut adresse) = (None, None, None, None);
    let mut i = args.iter();
    while let Some(name) = i.next() {
        let wert = i.next().ok_or(Startfehler::Aufruf)?;
        let platz = match name.as_str() {
            "--konfig" => &mut konfig,
            "--einstellungen" => &mut einstellungen,
            "--protokoll" => &mut protokoll,
            "--adresse" => &mut adresse,
            _ => return Err(Startfehler::Aufruf),
        };
        if platz.replace(wert.clone()).is_some() {
            return Err(Startfehler::Aufruf);
        }
    }
    let adresse: SocketAddr = adresse
        .as_deref()
        .unwrap_or(ADRESSE_VORGABE)
        .parse()
        .map_err(|_| Startfehler::Aufruf)?;
    if !ist_loopback(&adresse) {
        return Err(Startfehler::Aufruf);
    }
    Ok(Optionen {
        konfig: PathBuf::from(konfig.ok_or(Startfehler::Aufruf)?),
        einstellungen: PathBuf::from(einstellungen.ok_or(Startfehler::Aufruf)?),
        protokoll: PathBuf::from(protokoll.ok_or(Startfehler::Aufruf)?),
        adresse,
    })
}

/// The shield against core images, the first step of the program (section 10.1).
///
/// # Errors
///
/// [`Startfehler::Kernabbild`] when the memory cannot be shielded.
pub fn abschirmen() -> Result<(), Startfehler> {
    #[cfg(unix)]
    {
        kernabbild::abschirmen()
            .map(|_| ())
            .map_err(|_| Startfehler::Kernabbild)
    }
    #[cfg(not(unix))]
    {
        Err(Startfehler::Kernabbild)
    }
}

fn objekt<'a>(
    w: &'a Value,
    erlaubt: &[&str],
    pflicht: &[&str],
) -> Result<&'a Map<String, Value>, Startfehler> {
    let Value::Object(m) = w else {
        return Err(Startfehler::KonfigUngueltig);
    };
    if m.keys().all(|k| erlaubt.contains(&k.as_str())) && pflicht.iter().all(|k| m.contains_key(*k))
    {
        Ok(m)
    } else {
        Err(Startfehler::KonfigUngueltig)
    }
}

fn text<'a>(
    m: &'a Map<String, Value>,
    k: &str,
    laenge: std::ops::RangeInclusive<usize>,
) -> Result<&'a str, Startfehler> {
    match m.get(k) {
        Some(Value::String(s)) if laenge.contains(&s.len()) && !s.chars().any(char::is_control) => {
            Ok(s)
        }
        _ => Err(Startfehler::KonfigUngueltig),
    }
}

fn abs_pfad(m: &Map<String, Value>, k: &str, max: usize) -> Result<PathBuf, Startfehler> {
    let s = text(m, k, 2..=max)?;
    if s.starts_with('/') {
        Ok(PathBuf::from(s))
    } else {
        Err(Startfehler::KonfigUngueltig)
    }
}

/// The path of the file of the company default, from the configuration (never from the environment). It is read apart from
/// [`konfig_lesen`], so that the type [`Konfig`] of the interface does not change.
///
/// # Errors
///
/// [`Startfehler::KonfigUngueltig`].
pub fn firmenvorgabe_pfad(bytes: &[u8]) -> Result<PathBuf, Startfehler> {
    let wert = crate::http::json::lesen(bytes).ok_or(Startfehler::KonfigUngueltig)?;
    match &wert {
        Value::Object(m) => abs_pfad(m, "firmenvorgabe", 1024),
        _ => Err(Startfehler::KonfigUngueltig),
    }
}

/// The accounts of the list `admins` of the company default, after the check of its origin (H3: owner root or the helper
/// user, no right for others, the parents up to `/`) and of its form (H4). An account with `_` at the start is no admin. A
/// file that is missing or not safe is an error, not an empty list: the service does not start without it (fail closed).
///
/// # Errors
///
/// [`Startfehler::EinstellungenUngueltig`].
pub fn admin_konten(
    pfad: &Path,
    eigner: vorgabe_leser::Eigner,
) -> Result<Vec<String>, Startfehler> {
    let pfad = pfad.to_str().ok_or(Startfehler::EinstellungenUngueltig)?;
    let vorgabe =
        vorgabe_leser::pruefen(pfad, eigner).map_err(|_| Startfehler::EinstellungenUngueltig)?;
    Ok(vorgabe
        .admins
        .into_iter()
        .filter(|k| !k.starts_with('_'))
        .collect())
}

/// The pseudonyms of the admin accounts, asked at the decision point as the kind `brain_mensch` (key equal to the account).
/// An account that the decision point does not know, a silent decision point, an answer that is no pseudonym and an account
/// with `_` at the start give no admin. Each pseudonym stands once.
#[must_use]
pub fn admins_aufloesen(konten: &[String], stelle: &dyn Stelle) -> Vec<String> {
    let mut aus: Vec<String> = Vec::new();
    for k in konten.iter().filter(|k| !k.starts_with('_')) {
        if let Ok(ps) = stelle.pseudonym(k)
            && crate::rechte::pseudonym_form(&ps)
            && !aus.contains(&ps)
        {
            aus.push(ps);
        }
    }
    aus
}

/// Whether `s` is `https://<host>[:<port>]` with a host of `[a-z0-9.-]`.
fn ursprung_ok(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let (host, port) = match rest.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (rest, None),
    };
    (1..=253).contains(&host.len())
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        && port.is_none_or(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `s` is `http://127.0.0.1:<port>` or `http://[::1]:<port>`.
fn forgejo_basis_ok(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("http://") else {
        return false;
    };
    let Some(port) = rest
        .strip_prefix("127.0.0.1:")
        .or_else(|| rest.strip_prefix("[::1]:"))
    else {
        return false;
    };
    (1..=5).contains(&port.len()) && port.bytes().all(|b| b.is_ascii_digit())
}

/// Reads the configuration of section 10.2 (`$defs.konfig`): a closed form. A missing or unknown `betrieb` is `aus`
/// (section 5.1); every other violation is an error of the start.
///
/// # Errors
///
/// [`Startfehler::KonfigUngueltig`].
#[allow(
    clippy::too_many_lines,
    reason = "one closed form read field by field in the order of `$defs.konfig`, so it can be held against the schema"
)]
pub fn konfig_lesen(bytes: &[u8]) -> Result<Konfig, Startfehler> {
    let wert = crate::http::json::lesen(bytes).ok_or(Startfehler::KonfigUngueltig)?;
    let m = objekt(
        &wert,
        &[
            "fassung",
            "betrieb",
            "ursprung",
            "forgejo",
            "stelle",
            "chat",
            "suche",
            "socket_ordner",
            "modellweg",
            "firmenvorgabe",
            "hinweis_gesperrt",
            "geschuetzt",
        ],
        &[
            "fassung",
            "ursprung",
            "forgejo",
            "stelle",
            "chat",
            "suche",
            "socket_ordner",
            "modellweg",
            "firmenvorgabe",
            "hinweis_gesperrt",
            "geschuetzt",
        ],
    )?;
    if m.get("fassung") != Some(&Value::from(1)) {
        return Err(Startfehler::KonfigUngueltig);
    }
    let betrieb = Betrieb::lesen(m.get("betrieb").and_then(Value::as_str));
    let ursprung = text(m, "ursprung", 9..=300)?;
    if !ursprung_ok(ursprung) {
        return Err(Startfehler::KonfigUngueltig);
    }
    let f = objekt(
        m.get("forgejo").unwrap_or(&Value::Null),
        &[
            "basis",
            "oeffentlich",
            "client_id",
            "client_geheimnis_datei",
            "ereignis_geheimnis_datei",
        ],
        &[
            "basis",
            "oeffentlich",
            "client_id",
            "client_geheimnis_datei",
            "ereignis_geheimnis_datei",
        ],
    )?;
    let basis = text(f, "basis", 1..=64)?;
    if !forgejo_basis_ok(basis) {
        return Err(Startfehler::KonfigUngueltig);
    }
    let oeffentlich = text(f, "oeffentlich", 9..=300)?;
    if !ursprung_ok(oeffentlich) {
        return Err(Startfehler::KonfigUngueltig);
    }
    let stelle = objekt(
        m.get("stelle").unwrap_or(&Value::Null),
        &["kanal", "uid", "schluessel_h1_bm"],
        &["kanal", "uid"],
    )?;
    // the account of the point: a uid of `peerkanal` (0 to 4294967294), never taken from the owner of a folder
    let stelle_uid = stelle
        .get("uid")
        .and_then(Value::as_u64)
        .and_then(|u| u32::try_from(u).ok())
        .filter(|u| *u < u32::MAX)
        .ok_or(Startfehler::KonfigUngueltig)?;
    let stelle_schluessel_h1_bm = match stelle.get("schluessel_h1_bm") {
        None => None,
        Some(_) => Some(abs_pfad(stelle, "schluessel_h1_bm", 1024)?),
    };
    let chat = objekt(
        m.get("chat").unwrap_or(&Value::Null),
        &["routen"],
        &["routen"],
    )?;
    let Some(Value::Array(routen)) = chat.get("routen") else {
        return Err(Startfehler::KonfigUngueltig);
    };
    if routen.len() > 64 {
        return Err(Startfehler::KonfigUngueltig);
    }
    let mut chat_routen = Vec::new();
    for r in routen {
        let r = objekt(r, &["route", "modell"], &["route", "modell"])?;
        let route = text(r, "route", 1..=64)?;
        if !schluessel_ok(route) {
            return Err(Startfehler::KonfigUngueltig);
        }
        chat_routen.push((route.to_string(), text(r, "modell", 1..=128)?.to_string()));
    }
    let suche = objekt(
        m.get("suche").unwrap_or(&Value::Null),
        &["rangkern", "stufen_ordner"],
        &["rangkern", "stufen_ordner"],
    )?;
    let modellweg = objekt(
        m.get("modellweg").unwrap_or(&Value::Null),
        &["programm", "ziele"],
        &["programm", "ziele"],
    )?;
    let Some(Value::Array(ziele)) = modellweg.get("ziele") else {
        return Err(Startfehler::KonfigUngueltig);
    };
    if ziele.len() > 64 {
        return Err(Startfehler::KonfigUngueltig);
    }
    let mut modellziele = Vec::new();
    for z in ziele {
        let z = objekt(
            z,
            &["route", "ziel", "schluessel_datei"],
            &["route", "ziel", "schluessel_datei"],
        )?;
        let route = text(z, "route", 1..=64)?;
        let ziel = text(z, "ziel", 8..=500)?;
        if !schluessel_ok(route)
            || !(ziel.starts_with("http://") || ziel.starts_with("https://"))
            || ziel.chars().any(char::is_whitespace)
        {
            return Err(Startfehler::KonfigUngueltig);
        }
        modellziele.push(Modellziel {
            route: route.to_string(),
            ziel: ziel.to_string(),
            schluessel_datei: abs_pfad(z, "schluessel_datei", 1024)?,
        });
    }
    let hinweis = match m.get("hinweis_gesperrt").and_then(Value::as_str) {
        Some("zahl") => Hinweis::Zahl,
        Some("nie_kundendaten") => Hinweis::NieKundendaten,
        Some("aus") => Hinweis::Aus,
        _ => return Err(Startfehler::KonfigUngueltig),
    };
    let Some(Value::Array(muster)) = m.get("geschuetzt") else {
        return Err(Startfehler::KonfigUngueltig);
    };
    if muster.len() > 64 {
        return Err(Startfehler::KonfigUngueltig);
    }
    let geschuetzt = muster
        .iter()
        .map(|v| match v {
            Value::String(s) if (1..=256).contains(&s.len()) => Ok(s.clone()),
            _ => Err(Startfehler::KonfigUngueltig),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Konfig {
        betrieb,
        ursprung: ursprung.to_string(),
        forgejo_basis: basis.to_string(),
        forgejo_oeffentlich: oeffentlich.to_string(),
        client_id: text(f, "client_id", 1..=128)?.to_string(),
        client_geheimnis_datei: abs_pfad(f, "client_geheimnis_datei", 1024)?,
        ereignis_geheimnis_datei: abs_pfad(f, "ereignis_geheimnis_datei", 1024)?,
        stelle_kanal: abs_pfad(stelle, "kanal", 107)?,
        stelle_uid,
        stelle_schluessel_h1_bm,
        chat_routen,
        rangkern: abs_pfad(suche, "rangkern", 1024)?,
        stufen_ordner: abs_pfad(suche, "stufen_ordner", 1024)?,
        einstellungen: PathBuf::new(),
        protokoll_ordner: PathBuf::new(),
        socket_ordner: abs_pfad(m, "socket_ordner", 1024)?,
        modellweg: abs_pfad(modellweg, "programm", 1024)?,
        modellziele,
        hinweis,
        geschuetzt,
    })
}

/// Reads a secret from a file: the file must be there, belong to no one else (no right for group or others) and hold a
/// text; a trailing line break is cut. An empty secret is an error of the start, never a door that is always open.
///
/// # Errors
///
/// [`Startfehler::KonfigUngueltig`].
pub fn geheimnis_lesen(pfad: &Path) -> Result<Vec<u8>, Startfehler> {
    let meta = std::fs::metadata(pfad).map_err(|_| Startfehler::KonfigUngueltig)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 {
            return Err(Startfehler::KonfigUngueltig);
        }
    }
    #[cfg(not(unix))]
    if !meta.is_file() {
        return Err(Startfehler::KonfigUngueltig);
    }
    let mut roh = std::fs::read(pfad).map_err(|_| Startfehler::KonfigUngueltig)?;
    while matches!(roh.last(), Some(b'\n' | b'\r')) {
        roh.pop();
    }
    if roh.is_empty() {
        return Err(Startfehler::KonfigUngueltig);
    }
    Ok(roh)
}

/// Whether an owner may own the settings: root, or the account that owns the folder of the log (the service account).
#[cfg(unix)]
fn besitzer_ok(uid: u32, dienst: u32) -> bool {
    uid == 0 || uid == dienst
}

/// Reads the file of the settings (section 10.3). The settings carry the reading classes, and later the roles and the groups
/// (admins), so a person must not be able to write them: every parent of the folder up to `/` is a folder of root that the
/// group and others may not write (as for the company default, `vorgabe-leser`), the folder belongs to root or to the service
/// account (the owner of the folder of the log), and the file is a plain file (no link) of root or the service account. The
/// file is checked at its open descriptor (`fstat`, the same file as `lstat` before the open) and read from that descriptor,
/// never a second time over the path. A relative path has no parents to check and is refused.
///
/// # Errors
///
/// [`Startfehler::EinstellungenUngueltig`] when the file cannot be read or one of the conditions does not hold.
pub fn einstellungen_lesen(pfad: &Path, protokoll: &Path) -> Result<Vec<u8>, Startfehler> {
    einstellungen_lesen_in(pfad, protokoll, true)
}

/// Whether a parent of the folder of the settings is safe: a folder (no link) of root without write for group and others.
#[cfg(unix)]
fn elter_sicher(m: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    m.is_dir() && m.uid() == 0 && m.permissions().mode() & 0o022 == 0
}

/// [`einstellungen_lesen`]; `eltern` false skips the parents, for a test in a temporary folder that others may write.
#[cfg(unix)]
fn einstellungen_lesen_in(
    pfad: &Path,
    protokoll: &Path,
    eltern: bool,
) -> Result<Vec<u8>, Startfehler> {
    use std::io::Read as _;
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let fehler = || Startfehler::EinstellungenUngueltig;
    let dienst = std::fs::metadata(protokoll).map_err(|_| fehler())?.uid();
    let ordner = pfad
        .parent()
        .filter(|o| !o.as_os_str().is_empty())
        .ok_or_else(fehler)?;
    if eltern
        && (!ordner.is_absolute()
            || !ordner
                .ancestors()
                .skip(1)
                .all(|p| std::fs::symlink_metadata(p).is_ok_and(|m| elter_sicher(&m))))
    {
        return Err(fehler());
    }
    let sicher =
        |m: &std::fs::Metadata| besitzer_ok(m.uid(), dienst) && m.permissions().mode() & 0o022 == 0;
    let o = std::fs::symlink_metadata(ordner).map_err(|_| fehler())?;
    let vorher = std::fs::symlink_metadata(pfad).map_err(|_| fehler())?;
    if !(o.is_dir() && sicher(&o) && vorher.is_file()) {
        return Err(fehler());
    }
    let mut datei = File::open(pfad).map_err(|_| fehler())?;
    let jetzt = datei.metadata().map_err(|_| fehler())?;
    let gleich = jetzt.dev() == vorher.dev() && jetzt.ino() == vorher.ino();
    if !(gleich && jetzt.is_file() && sicher(&jetzt)) {
        return Err(fehler());
    }
    let mut roh = Vec::new();
    datei.read_to_end(&mut roh).map_err(|_| fehler())?;
    Ok(roh)
}

/// Without owner and mode bits the conditions cannot be checked, so the start fails closed.
#[cfg(not(unix))]
fn einstellungen_lesen_in(
    _pfad: &Path,
    _protokoll: &Path,
    _eltern: bool,
) -> Result<Vec<u8>, Startfehler> {
    Err(Startfehler::EinstellungenUngueltig)
}

/// Builds the settings of the service from the configuration and the bytes of the settings file (contract 2, version 3):
/// the gate of contract 3 and the reading classes of the persons, from the same source as the gate of the workbench.
///
/// `Lage.gruppen` and `Lage.admins` stay empty here. Version 1 knows no groups (an entry of the level `gruppe` is checked but
/// never applies); the admins come from the company default and the decision point, set by the caller ([`admin_konten`],
/// [`admins_aufloesen`]).
///
/// # Errors
///
/// [`Startfehler::EinstellungenUngueltig`].
pub fn lage_bauen(konfig: Konfig, bytes: &[u8]) -> Result<Lage, Startfehler> {
    use datentor::person::{Leseeintrag, PersonEbene, Personen};
    use einstellungen::{Leseebene, lesen};
    let einst = lesen(bytes).map_err(|_| Startfehler::EinstellungenUngueltig)?;
    let vorgabe =
        datentor::einst::vorgabe_aus(&einst).map_err(|_| Startfehler::EinstellungenUngueltig)?;
    let mut eintraege = Vec::new();
    for e in einst.leseklassen() {
        let ebene = match e.ebene() {
            Leseebene::Nutzer => PersonEbene::Nutzer,
            Leseebene::Gruppe => PersonEbene::Gruppe,
            _ => return Err(Startfehler::EinstellungenUngueltig),
        };
        eintraege.push(Leseeintrag {
            ebene,
            wer: e.wer().to_string(),
            klasse: e.klasse().to_string(),
        });
    }
    // The whole list is checked, so a bad entry still refuses the file. In version 1 `braind` knows no groups: an entry of the
    // level `gruppe` never applies, whatever the file says (README 10.3, Offen F7).
    Personen::neu(&vorgabe, eintraege.clone()).map_err(|_| Startfehler::EinstellungenUngueltig)?;
    eintraege.retain(|e| e.ebene == PersonEbene::Nutzer);
    let personen =
        Personen::neu(&vorgabe, eintraege).map_err(|_| Startfehler::EinstellungenUngueltig)?;
    Ok(Lage {
        konfig,
        vorgabe,
        personen,
        gruppen: Vec::new(),
        admins: Vec::new(),
        sortierung: crate::suche::sortierung::Sortierwahl::aus_einstellungen(&einst),
        schreiben: schreiben_aus(&einst),
        orte: einst.orte().to_vec(),
    })
}

/// The block `schreiben` of the settings in the form of the write gate (contract 2, version 3; contract `schreibtor`,
/// section 7). The crate `einstellungen` has checked the form and the classes, so this only copies.
fn schreiben_aus(einst: &einstellungen::Einstellungen) -> schreibtor::Schreiben {
    schreibtor::Schreiben {
        vorbelegung_mensch: match einst.vorbelegung_mensch() {
            einstellungen::Vorbelegung::Auto => schreibtor::Vorbelegung::Auto,
            einstellungen::Vorbelegung::Keine => schreibtor::Vorbelegung::Keine,
        },
        regeln: einst
            .schreibregeln()
            .iter()
            .map(|r| schreibtor::Regel {
                schluessel: r.schluessel().to_owned(),
                ordner: r.ordner().to_owned(),
                kennzeichen: r.kennzeichen().map(str::to_owned),
                klasse: r.klasse().to_owned(),
            })
            .collect(),
    }
}

/// The exclusive lock file of the folder of the log (section 10.4). The lock lives as long as the returned file.
///
/// # Errors
///
/// [`Startfehler::ProtokollOrdner`] when the folder is missing or no folder, [`Startfehler::AdresseBelegt`] when another
/// process holds the lock.
pub fn sperren(ordner: &Path) -> Result<File, Startfehler> {
    if !ordner.is_dir() {
        return Err(Startfehler::ProtokollOrdner);
    }
    let datei = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(ordner.join(SPERRE))
        .map_err(|_| Startfehler::ProtokollOrdner)?;
    match datei.try_lock() {
        Ok(()) => Ok(datei),
        Err(std::fs::TryLockError::WouldBlock) => Err(Startfehler::AdresseBelegt),
        Err(std::fs::TryLockError::Error(_)) => Err(Startfehler::ProtokollOrdner),
    }
}

/// The four parts the service runs with. The program of part a builds them in `src/main.rs`.
pub struct Teile {
    /// Part b, rights.
    pub rechte: Arc<dyn Rechte>,
    /// Part b, write path.
    pub schreibweg: Arc<dyn Schreibweg>,
    /// Part c, search.
    pub suche: Arc<dyn Suche>,
    /// Part c, chat.
    pub chat: Arc<dyn Chat>,
    /// The decision point: it gives the pseudonyms of the admin accounts (kind `brain_mensch`).
    pub stelle: Arc<dyn Stelle>,
}

/// A service that is ready: the frame and the bound listener.
pub struct Bereit {
    /// The frame with the settings, the parts and the memory of part a.
    pub rahmen: Arc<Rahmen>,
    /// The listener, bound on the loopback.
    pub listener: TcpListener,
    /// The files of the settings that the reload watches.
    pub dateien: (PathBuf, PathBuf, PathBuf),
    /// The decision point, for the admins of the reload.
    pub stelle: Arc<dyn Stelle>,
    /// The lock file; the lock ends with it.
    _sperre: File,
}

/// The start of section 10.1 after the shield: configuration, settings, lock file, parts, listener.
///
/// # Errors
///
/// The error of the first step that fails, with its exit code ([`Startfehler::exit`]).
pub fn bereit_machen(
    o: &Optionen,
    teile: &dyn Fn(&Lage) -> Result<Teile, Startfehler>,
) -> Result<Bereit, Startfehler> {
    let konfig_bytes = std::fs::read(&o.konfig).map_err(|_| Startfehler::KonfigUngueltig)?;
    let mut konfig = konfig_lesen(&konfig_bytes)?;
    let firmenvorgabe = firmenvorgabe_pfad(&konfig_bytes)?;
    let konten = admin_konten(&firmenvorgabe, vorgabe_leser::Eigner::helfer())?;
    konfig.einstellungen.clone_from(&o.einstellungen);
    konfig.protokoll_ordner.clone_from(&o.protokoll);
    geheimnis_lesen(&konfig.client_geheimnis_datei)?;
    let ereignis = geheimnis_lesen(&konfig.ereignis_geheimnis_datei)?;
    let einst_bytes = einstellungen_lesen(&o.einstellungen, &o.protokoll)?;
    let mut lage = lage_bauen(konfig, &einst_bytes)?;
    let sperre = sperren(&o.protokoll)?;
    let t = teile(&lage)?;
    lage.admins = admins_aufloesen(&konten, &*t.stelle);
    let dienst = Dienst {
        lage: std::sync::RwLock::new(Arc::new(lage)),
        rechte: t.rechte,
        schreibweg: t.schreibweg,
        suche: t.suche,
        chat: t.chat,
    };
    let schreiber = Box::new(Kette {
        ordner: o.protokoll.clone(),
    });
    let rahmen = Arc::new(Rahmen::neu(dienst, schreiber, ereignis));
    let listener = TcpListener::bind(o.adresse).map_err(|_| Startfehler::AdresseBelegt)?;
    Ok(Bereit {
        rahmen,
        listener,
        dateien: (o.konfig.clone(), o.einstellungen.clone(), firmenvorgabe),
        stelle: t.stelle,
        _sperre: sperre,
    })
}

/// The settings with the switch `aus`: what holds when a changed file is invalid (section 10.3).
#[must_use]
pub fn gesperrt(lage: &Lage) -> Lage {
    let mut l = lage.clone();
    l.konfig.betrieb = Betrieb::Aus;
    l
}

/// Reads both files again and swaps the settings. An invalid file switches the service to `aus` and keeps it there until
/// the next start; a switch away from `aus` needs a restart (section 5.1), so a valid file never reopens it.
///
/// The admins come from the company default on every reload: its origin is checked again, and the pseudonyms are asked at the
/// decision point again. If either fails, the service goes to `aus`, as at the start.
pub fn neu_laden(rahmen: &Rahmen, stelle: &dyn Stelle, konfig: &Path, einstellungen: &Path) {
    let alt = rahmen.lage();
    if !alt.konfig.betrieb.laeuft() {
        return;
    }
    let gelesen = std::fs::read(konfig)
        .map_err(|_| Startfehler::KonfigUngueltig)
        .and_then(|b| {
            let konten = admin_konten(&firmenvorgabe_pfad(&b)?, vorgabe_leser::Eigner::helfer())?;
            Ok((konfig_lesen(&b)?, konten))
        })
        .and_then(|(mut k, konten)| {
            k.einstellungen.clone_from(&alt.konfig.einstellungen);
            k.protokoll_ordner.clone_from(&alt.konfig.protokoll_ordner);
            let e = einstellungen_lesen(einstellungen, &alt.konfig.protokoll_ordner)?;
            let mut lage = lage_bauen(k, &e)?;
            lage.admins = admins_aufloesen(&konten, stelle);
            Ok(lage)
        });
    match gelesen {
        Ok(neu) => rahmen.lage_tauschen(neu),
        Err(_) => rahmen.lage_tauschen(gesperrt(&alt)),
    }
}

fn stempel(p: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Watches the three files (configuration, settings, company default) in a thread of its own until `halt` is set and reloads when one of them changes.
pub fn beobachten(
    rahmen: Arc<Rahmen>,
    stelle: Arc<dyn Stelle>,
    dateien: (PathBuf, PathBuf, PathBuf),
    halt: Arc<Halt>,
) {
    let _ = thread::Builder::new().spawn(move || {
        let stand = |d: &(PathBuf, PathBuf, PathBuf)| (stempel(&d.0), stempel(&d.1), stempel(&d.2));
        let mut zuletzt = stand(&dateien);
        while !halt.ist_gestoppt() {
            thread::sleep(Duration::from_secs(BEOBACHTEN_S));
            let jetzt = stand(&dateien);
            if jetzt != zuletzt {
                zuletzt = jetzt;
                neu_laden(&rahmen, &*stelle, &dateien.0, &dateien.1);
            }
        }
    });
}

/// Runs the service until `halt` is set.
pub fn bedienen(bereit: &Bereit, halt: &Arc<Halt>) {
    beobachten(
        Arc::clone(&bereit.rahmen),
        Arc::clone(&bereit.stelle),
        bereit.dateien.clone(),
        Arc::clone(halt),
    );
    laufen(&bereit.listener, &bereit.rahmen, halt);
    bereit.rahmen.dienst.suche.beenden();
}

#[cfg(test)]
mod tests {
    use super::{
        ADRESSE_VORGABE, admins_aufloesen, firmenvorgabe_pfad, forgejo_basis_ok, konfig_lesen,
        optionen, ursprung_ok,
    };
    #[cfg(unix)]
    use super::{admin_konten, einstellungen_lesen_in};
    use crate::schreiben::{Stelle, Stellenantwort};
    use crate::{Betrieb, Startfehler};
    use crate::{Fehlercode, Freigabestand};
    use serde_json::{Value, json};

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn the_call_wants_every_option_once() {
        let o = optionen(&args(&[
            "--konfig",
            "/k",
            "--einstellungen",
            "/e",
            "--protokoll",
            "/p",
        ]))
        .expect("ok");
        assert_eq!(o.adresse.to_string(), ADRESSE_VORGABE);
        let o = optionen(&args(&[
            "--protokoll",
            "/p",
            "--adresse",
            "[::1]:9",
            "--konfig",
            "/k",
            "--einstellungen",
            "/e",
        ]))
        .expect("ok");
        assert_eq!(o.adresse.to_string(), "[::1]:9");
        let ganz = [
            "--konfig",
            "/k",
            "--einstellungen",
            "/e",
            "--protokoll",
            "/p",
        ];
        let bad = Err(Startfehler::Aufruf);
        assert_eq!(optionen(&args(&ganz[..4])), bad);
        assert_eq!(optionen(&args(&[])), bad);
        let mut doppelt = ganz.to_vec();
        doppelt.extend(["--konfig", "/x"]);
        assert_eq!(optionen(&args(&doppelt)), bad);
        let mut unbekannt = ganz.to_vec();
        unbekannt.extend(["--leise", "1"]);
        assert_eq!(optionen(&args(&unbekannt)), bad);
        let mut ohne_wert = ganz.to_vec();
        ohne_wert.push("--adresse");
        assert_eq!(optionen(&args(&ohne_wert)), bad);
        for adresse in [
            "0.0.0.0:8470",
            "192.168.0.1:8470",
            "127.0.0.1",
            "localhost:80",
            "[::]:1",
        ] {
            let mut a = ganz.to_vec();
            a.extend(["--adresse", adresse]);
            assert_eq!(optionen(&args(&a)), bad, "{adresse}");
        }
    }

    fn gut() -> Value {
        json!({
            "fassung": 1,
            "betrieb": "werkbank",
            "ursprung": "https://brain.example.test",
            "forgejo": {
                "basis": "http://127.0.0.1:3000",
                "oeffentlich": "https://forgejo.example.test",
                "client_id": "braind",
                "client_geheimnis_datei": "/etc/braind/client",
                "ereignis_geheimnis_datei": "/etc/braind/ereignis"
            },
            "stelle": {"kanal": "/run/stelle/kanal", "uid": 990},
            "chat": {"routen": [{"route": "lokal-l", "modell": "lokal-beispiel/modell-a"}]},
            "suche": {"rangkern": "/usr/lib/rangkern", "stufen_ordner": "/var/lib/braind/stufen"},
            "socket_ordner": "/run/braind",
            "firmenvorgabe": "/etc/werkbank/firmenvorgabe.json",
            "modellweg": {
                "programm": "/usr/lib/modellweg",
                "ziele": [{"route": "lokal-l", "ziel": "http://127.0.0.1:11434/v1", "schluessel_datei": "/etc/braind/schluessel"}]
            },
            "hinweis_gesperrt": "zahl",
            "geschuetzt": ["quellen/**"]
        })
    }

    fn lesen(w: &Value) -> Result<crate::Konfig, Startfehler> {
        konfig_lesen(w.to_string().as_bytes())
    }

    #[test]
    fn a_good_configuration_is_read() {
        let k = lesen(&gut()).expect("ok");
        assert_eq!(k.betrieb, Betrieb::Werkbank);
        assert_eq!(k.ursprung, "https://brain.example.test");
        assert_eq!((k.stelle_uid, k.stelle_schluessel_h1_bm), (990, None));
        let mut mit = gut();
        mit["stelle"]["schluessel_h1_bm"] = json!("/etc/braind/h1-bm.key");
        let k = lesen(&mit).expect("ok");
        assert_eq!(
            k.stelle_schluessel_h1_bm,
            Some(std::path::PathBuf::from("/etc/braind/h1-bm.key"))
        );
        let k = lesen(&gut()).expect("ok");
        assert_eq!(k.forgejo_basis, "http://127.0.0.1:3000");
        assert_eq!(k.forgejo_oeffentlich, "https://forgejo.example.test");
        assert_eq!(k.socket_ordner.to_str(), Some("/run/braind"));
        assert_eq!(k.modellweg.to_str(), Some("/usr/lib/modellweg"));
        assert_eq!(k.modellziele.len(), 1);
        assert_eq!(k.modellziele[0].ziel, "http://127.0.0.1:11434/v1");
        assert_eq!(
            k.chat_routen,
            vec![("lokal-l".to_string(), "lokal-beispiel/modell-a".to_string())]
        );
        assert_eq!(k.geschuetzt, vec!["quellen/**".to_string()]);
    }

    #[test]
    fn a_missing_or_unknown_switch_is_aus() {
        let mut w = gut();
        w.as_object_mut().expect("object").remove("betrieb");
        assert_eq!(lesen(&w).expect("ok").betrieb, Betrieb::Aus);
        let mut w = gut();
        w["betrieb"] = json!("wartung");
        assert_eq!(lesen(&w).expect("ok").betrieb, Betrieb::Aus);
        let mut w = gut();
        w["betrieb"] = json!(5);
        assert_eq!(lesen(&w).expect("ok").betrieb, Betrieb::Aus);
        let mut w = gut();
        w["betrieb"] = json!("angebunden");
        assert_eq!(lesen(&w).expect("ok").betrieb, Betrieb::Angebunden);
    }

    /// The account of the point (addendum 17.12.2026 of section 10.2): `stelle.uid` is mandatory and a uid of `peerkanal`;
    /// `stelle.schluessel_h1_bm` is optional and absolute; no other key.
    #[test]
    fn the_point_needs_its_uid() {
        let bad = Err(Startfehler::KonfigUngueltig);
        let aendern = |f: &dyn Fn(&mut Value)| {
            let mut w = gut();
            f(&mut w);
            lesen(&w).map(|_| ())
        };
        // the account of the point: mandatory, a uid of `peerkanal`; the key file optional and absolute
        for uid in [
            json!(-1),
            json!(4_294_967_295_u64),
            json!("990"),
            json!(1.5),
        ] {
            assert_eq!(aendern(&|w| w["stelle"]["uid"] = uid.clone()), bad, "{uid}");
        }
        assert_eq!(
            aendern(&|w| {
                w["stelle"].as_object_mut().expect("object").remove("uid");
            }),
            bad
        );
        assert_eq!(
            aendern(&|w| w["stelle"]["schluessel_h1_bm"] = json!("h1.key")),
            bad
        );
        assert_eq!(aendern(&|w| w["stelle"]["weiter"] = json!(1)), bad);
    }

    #[test]
    fn every_other_violation_is_an_error() {
        let bad = Err(Startfehler::KonfigUngueltig);
        let aendern = |f: &dyn Fn(&mut Value)| {
            let mut w = gut();
            f(&mut w);
            lesen(&w).map(|_| ())
        };
        assert_eq!(aendern(&|w| w["fassung"] = json!(2)), bad);
        assert_eq!(aendern(&|w| w["extra"] = json!(1)), bad);
        assert_eq!(
            aendern(&|w| w["ursprung"] = json!("http://brain.example.test")),
            bad
        );
        assert_eq!(
            aendern(&|w| w["ursprung"] = json!("https://Gross.example")),
            bad
        );
        assert_eq!(
            aendern(&|w| w["forgejo"]["basis"] = json!("http://192.168.0.1:3000")),
            bad
        );
        assert_eq!(
            aendern(&|w| w["forgejo"]["basis"] = json!("https://127.0.0.1:3000")),
            bad
        );
        assert_eq!(aendern(&|w| w["forgejo"]["client_id"] = json!("")), bad);
        assert_eq!(
            aendern(&|w| w["forgejo"]["oeffentlich"] = json!("http://forgejo.example.test")),
            bad
        );
        assert_eq!(
            aendern(&|w| {
                w["forgejo"]
                    .as_object_mut()
                    .expect("object")
                    .remove("oeffentlich");
            }),
            bad
        );
        assert_eq!(aendern(&|w| w["socket_ordner"] = json!("run/braind")), bad);
        assert_eq!(
            aendern(&|w| w["modellweg"]["ziele"][0]["ziel"] = json!("ftp://x.example.test")),
            bad
        );
        assert_eq!(
            aendern(&|w| w["modellweg"]["ziele"][0]["route"] = json!("Gross")),
            bad
        );
        assert_eq!(
            aendern(&|w| w["modellweg"]["ziele"][0]["schluessel_datei"] = json!("relativ")),
            bad
        );
        assert_eq!(
            aendern(&|w| {
                w.as_object_mut().expect("object").remove("modellweg");
            }),
            bad
        );
        assert_eq!(
            aendern(&|w| w["forgejo"]["client_geheimnis_datei"] = json!("relativ")),
            bad
        );
        assert_eq!(aendern(&|w| w["forgejo"]["zusatz"] = json!(1)), bad);
        assert_eq!(aendern(&|w| w["stelle"]["kanal"] = json!("kanal")), bad);
        assert_eq!(
            aendern(&|w| w["chat"]["routen"][0]["route"] = json!("Gross")),
            bad
        );
        assert_eq!(
            aendern(&|w| w["chat"]["routen"][0]["modell"] = json!("")),
            bad
        );
        assert_eq!(aendern(&|w| w["hinweis_gesperrt"] = json!("immer")), bad);
        assert_eq!(aendern(&|w| w["geschuetzt"] = json!([""])), bad);
        assert_eq!(
            aendern(&|w| w["geschuetzt"] = Value::Array(vec![json!("a"); 65])),
            bad
        );
        assert_eq!(
            aendern(&|w| w["chat"]["routen"] =
                Value::Array(vec![json!({"route": "a", "modell": "m"}); 65])),
            bad
        );
        assert_eq!(
            aendern(&|w| {
                w.as_object_mut().expect("object").remove("suche");
            }),
            bad
        );
        assert_eq!(konfig_lesen(b"[]").map(|_| ()), bad);
        assert_eq!(konfig_lesen(b"").map(|_| ()), bad);
        assert_eq!(
            konfig_lesen(br#"{"fassung":1,"fassung":1}"#).map(|_| ()),
            bad
        );
    }

    #[test]
    fn origin_and_forgejo_forms() {
        assert!(
            ursprung_ok("https://a.b")
                && ursprung_ok("https://a-b.c:8443")
                && ursprung_ok("https://localhost")
        );
        assert!(
            !ursprung_ok("https://")
                && !ursprung_ok("https://a:")
                && !ursprung_ok("https://a:123456")
                && !ursprung_ok("https://a:x")
        );
        assert!(
            !ursprung_ok("ftp://a")
                && !ursprung_ok("https://a/pfad")
                && !ursprung_ok("https://a b")
        );
        assert!(forgejo_basis_ok("http://127.0.0.1:3000") && forgejo_basis_ok("http://[::1]:3000"));
        assert!(
            !forgejo_basis_ok("http://127.0.0.1")
                && !forgejo_basis_ok("http://127.0.0.1:")
                && !forgejo_basis_ok("http://127.0.0.2:3000")
        );
        assert!(
            !forgejo_basis_ok("http://localhost:3000")
                && !forgejo_basis_ok("http://127.0.0.1:3000/x")
        );
    }

    /// A fresh folder in the temporary folder, with a settings file and a folder of the log, both of the current account.
    #[cfg(unix)]
    fn probe(name: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        use std::os::unix::fs::PermissionsExt as _;
        let wurzel =
            std::env::temp_dir().join(format!("braind-einst-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        let ordner = wurzel.join("etc");
        let protokoll = wurzel.join("protokoll");
        std::fs::create_dir_all(&ordner).expect("folder");
        std::fs::create_dir_all(&protokoll).expect("log folder");
        let datei = ordner.join("einstellungen.json");
        std::fs::write(&datei, b"{}").expect("file");
        std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o755)).expect("mode");
        std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o644)).expect("mode");
        (wurzel, datei, protokoll)
    }

    #[cfg(unix)]
    #[test]
    fn settings_of_the_service_account_that_nobody_else_may_write_are_read() {
        let (wurzel, datei, protokoll) = probe("gut");
        assert_eq!(
            einstellungen_lesen_in(&datei, &protokoll, false).expect("read"),
            b"{}"
        );
        let _ = std::fs::remove_dir_all(wurzel);
    }

    #[cfg(unix)]
    #[test]
    fn settings_that_the_group_or_others_may_write_are_refused() {
        use std::os::unix::fs::PermissionsExt as _;
        for (was, modus) in [("datei-gruppe", 0o664), ("datei-andere", 0o646)] {
            let (wurzel, datei, protokoll) = probe(was);
            std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(modus)).expect("mode");
            assert_eq!(
                einstellungen_lesen_in(&datei, &protokoll, false),
                Err(Startfehler::EinstellungenUngueltig),
                "{was}"
            );
            let _ = std::fs::remove_dir_all(wurzel);
        }
        for (was, modus) in [("ordner-gruppe", 0o775), ("ordner-andere", 0o757)] {
            let (wurzel, datei, protokoll) = probe(was);
            let ordner = datei.parent().expect("folder");
            std::fs::set_permissions(ordner, std::fs::Permissions::from_mode(modus)).expect("mode");
            assert_eq!(
                einstellungen_lesen_in(&datei, &protokoll, false),
                Err(Startfehler::EinstellungenUngueltig),
                "{was}"
            );
            let _ = std::fs::remove_dir_all(wurzel);
        }
    }

    /// The parents count in the delivered build: a good file in a temporary folder (its parents are no folders of root
    /// that nobody else may write) is refused there, and read only when the test skips the parents. A relative path has no
    /// parents to check and is refused too.
    #[cfg(unix)]
    #[test]
    fn the_parents_of_the_settings_up_to_the_root_count() {
        let (wurzel, datei, protokoll) = probe("eltern");
        assert_eq!(
            super::einstellungen_lesen(&datei, &protokoll),
            Err(Startfehler::EinstellungenUngueltig)
        );
        assert!(einstellungen_lesen_in(&datei, &protokoll, false).is_ok());
        assert_eq!(
            einstellungen_lesen_in(
                std::path::Path::new("etc/einstellungen.json"),
                &protokoll,
                true
            ),
            Err(Startfehler::EinstellungenUngueltig)
        );
        let wurzel_meta = std::fs::symlink_metadata("/").expect("root");
        assert!(super::elter_sicher(&wurzel_meta), "the root folder");
        let ordner_meta = std::fs::symlink_metadata(&wurzel).expect("folder");
        assert!(
            !super::elter_sicher(&ordner_meta),
            "a folder of the current account"
        );
        let datei_meta = std::fs::symlink_metadata(&datei).expect("file");
        assert!(!super::elter_sicher(&datei_meta), "a file");
        let _ = std::fs::remove_dir_all(wurzel);
    }

    #[cfg(unix)]
    #[test]
    fn settings_behind_a_link_or_of_a_foreign_owner_are_refused() {
        let (wurzel, datei, protokoll) = probe("link");
        let link = datei.with_file_name("link.json");
        std::os::unix::fs::symlink(&datei, &link).expect("link");
        assert_eq!(
            einstellungen_lesen_in(&link, &protokoll, false),
            Err(Startfehler::EinstellungenUngueltig)
        );
        assert_eq!(
            einstellungen_lesen_in(&wurzel.join("fehlt"), &protokoll, false),
            Err(Startfehler::EinstellungenUngueltig)
        );
        assert!(super::besitzer_ok(0, 1000));
        assert!(super::besitzer_ok(1000, 1000));
        assert!(!super::besitzer_ok(1001, 1000));
        let _ = std::fs::remove_dir_all(wurzel);
    }

    /// The counter-test of the origin: a file of a working copy that names the person as admin makes no admin. `braind` reads
    /// no `rollen` and no `admins` from the settings: the admins come only from the company default (checked for its origin),
    /// asked at the decision point.
    #[test]
    fn a_roles_field_in_the_settings_makes_no_admin() {
        let ps = "ps_0123456789abcdef0123456789abcdef";
        let w = json!({
            "fassung": 3,
            "klassen": ["a", "b"],
            "routen": [
                {"schluessel": "c", "art": "cloud", "klasse": "a", "netzziele": []},
                {"schluessel": "l", "art": "lokal", "klasse": "b",
                 "ziel": "http://127.0.0.1:11434/v1", "modell": "m", "netzziele": []}
            ],
            "kunden": [],
            "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
            "rollen": [{"pseudonym": ps, "rolle": "admin"}],
            "admins": [ps]
        });
        let k = lesen(&gut()).expect("configuration");
        if let Ok(l) = super::lage_bauen(k, w.to_string().as_bytes()) {
            assert!(l.admins.is_empty() && l.gruppen.is_empty());
        }
    }

    /// The settings of a gate test: version 3 with the classes `a` < `b` < `c`, the default level `a`, and the fields given.
    fn lage_mit(mehr: &Value) -> crate::Lage {
        let mut w = json!({
            "fassung": 3,
            "klassen": ["a", "b", "c"],
            "vorgabestufe": "a",
            "routen": [
                {"schluessel": "l", "art": "lokal", "klasse": "c",
                 "ziel": "http://127.0.0.1:11434/v1", "modell": "m", "netzziele": []}
            ],
            "kunden": [],
            "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
        });
        for (k, v) in mehr.as_object().expect("object") {
            w[k] = v.clone();
        }
        let k = lesen(&gut()).expect("configuration");
        super::lage_bauen(k, w.to_string().as_bytes()).expect("settings")
    }

    /// One call of the gate of the program (`EchtesTor::neu` with the places of the settings) for a person who creates
    /// `pfad` in the room `r-eins` without picking a class.
    fn anlegen(lage: &crate::Lage, pfad: &str) -> crate::schreiben::Torantwort {
        use crate::schreiben::tor::EchtesTor;
        use crate::schreiben::{Orte as _, OrteDerEinstellungen, Schreibtor as _};
        let ort = OrteDerEinstellungen.ortsklasse(lage, "r-eins", pfad);
        let kontext = json!({"herkunft": "mensch", "sitzung": null, "route": null, "freigabe": null,
                             "person": "ps_0123456789abcdef0123456789abcdef", "entscheidend": null});
        let situation = json!({"ziel": {"vorhanden": false}, "ort": ort, "kennzeichen": [],
                               "erkannt": {"klasse": null, "kunden": []}, "erbe": null});
        let anfrage = json!({"art": "anlegen", "ziel": pfad, "inhalt": "x"});
        EchtesTor::neu().entscheide(lage, &anfrage, &kontext, &situation)
    }

    fn klasse(k: &str) -> crate::schreiben::Torantwort {
        crate::schreiben::Torantwort::Schreiben {
            klasse: k.to_owned(),
            kunde: None,
        }
    }

    /// A rule of the admins and a place from the settings file work in the gate of the program: the rule raises a note under
    /// its folder, the place raises a note under its folder, and elsewhere the default level holds. The counter-proofs (the
    /// gate with the block that is missing, the places without a class) turn this test red.
    #[test]
    fn a_rule_and_a_place_of_the_file_work_in_the_gate() {
        let lage = lage_mit(&json!({
            "schreiben": {"regeln": [{"schluessel": "r-kunden", "ordner": "kunden/o", "klasse": "c"}]},
            "orte": [{"schluessel": "o-intern", "raum": "r-eins", "ordner": "intern", "klasse": "b"}]
        }));
        assert_eq!(anlegen(&lage, "kunden/o/x.md"), klasse("c"));
        assert_eq!(anlegen(&lage, "intern/x.md"), klasse("b"));
        assert_eq!(anlegen(&lage, "sonst/x.md"), klasse("a"));
        // a file without the block and the places: the default level everywhere
        let leer = lage_mit(&json!({}));
        assert_eq!(anlegen(&leer, "kunden/o/x.md"), klasse("a"));
        assert_eq!(anlegen(&leer, "intern/x.md"), klasse("a"));
    }

    /// `vorbelegung_mensch: keine` of the file holds in the gate: a person must pick a class.
    #[test]
    fn the_choice_in_advance_of_the_file_works_in_the_gate() {
        let lage = lage_mit(&json!({"schreiben": {"vorbelegung_mensch": "keine"}}));
        assert_eq!(
            anlegen(&lage, "x.md"),
            crate::schreiben::Torantwort::Abgelehnt("klasse-wahl-fehlt".to_owned())
        );
    }

    /// Version 1 has no groups: a reading class of the level `gruppe` gives nobody a class, not even a person whose group
    /// the session would name.
    #[test]
    fn a_reading_class_of_the_level_group_gives_nobody_a_class() {
        use datentor::person::Person;
        let w = json!({
            "fassung": 3,
            "klassen": ["a", "b"],
            "routen": [
                {"schluessel": "c", "art": "cloud", "klasse": "a", "netzziele": []},
                {"schluessel": "l", "art": "lokal", "klasse": "b",
                 "ziel": "http://127.0.0.1:11434/v1", "modell": "m", "netzziele": []}
            ],
            "kunden": [],
            "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
            "leseklassen": [
                {"ebene": "gruppe", "wer": "g-team", "klasse": "b"},
                {"ebene": "nutzer", "wer": "ps_0000000000000000000000000000e1e1", "klasse": "a"}
            ]
        });
        let k = lesen(&gut()).expect("configuration");
        let l = super::lage_bauen(k, w.to_string().as_bytes()).expect("settings");
        let mit_gruppe = Person {
            nutzer: Some("ps_0000000000000000000000000000e2e2"),
            gruppen: &["g-team"],
        };
        assert_eq!(l.personen.leseklasse(&mit_gruppe), None);
        let eigene = Person {
            nutzer: Some("ps_0000000000000000000000000000e1e1"),
            gruppen: &["g-team"],
        };
        assert_eq!(l.personen.leseklasse(&eigene), Some("a"));
    }

    /// A decision point that knows some accounts, is silent, or answers with something that is no pseudonym.
    struct Pruefstelle {
        stumm: bool,
    }

    impl Stelle for Pruefstelle {
        fn pseudonym(&self, kennung: &str) -> Result<String, Fehlercode> {
            if self.stumm {
                return Err(Fehlercode::StelleStumm);
            }
            match kennung {
                "anna" => Ok("ps_0123456789abcdef0123456789abcdef".to_string()),
                "_intern" => Ok("ps_ffffffffffffffffffffffffffffffff".to_string()),
                "kaputt" => Ok("anna".to_string()),
                _ => Err(Fehlercode::NichtGefunden),
            }
        }

        fn anfragen(&self, _p: &str, _w: &str, _a: &Value) -> Result<Stellenantwort, Fehlercode> {
            Err(Fehlercode::StelleStumm)
        }

        fn stand(&self, _k: &str) -> Result<Freigabestand, Fehlercode> {
            Err(Fehlercode::StelleStumm)
        }

        fn einloesen(&self, _k: &str) -> Result<(Value, String), Fehlercode> {
            Err(Fehlercode::StelleStumm)
        }
    }

    fn konten(k: &[&str]) -> Vec<String> {
        k.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn a_known_account_gives_its_pseudonym_as_admin() {
        let a = admins_aufloesen(&konten(&["anna", "anna"]), &Pruefstelle { stumm: false });
        assert_eq!(a, vec!["ps_0123456789abcdef0123456789abcdef".to_string()]);
    }

    #[test]
    fn an_unknown_account_a_silent_point_a_bad_answer_and_an_underscore_give_no_admin() {
        let offen = Pruefstelle { stumm: false };
        assert_eq!(
            admins_aufloesen(&konten(&["fremd"]), &offen),
            [] as [String; 0]
        );
        assert_eq!(
            admins_aufloesen(&konten(&["_intern"]), &offen),
            [] as [String; 0]
        );
        assert_eq!(
            admins_aufloesen(&konten(&["kaputt"]), &offen),
            [] as [String; 0]
        );
        assert_eq!(
            admins_aufloesen(&konten(&["anna"]), &Pruefstelle { stumm: true }),
            [] as [String; 0]
        );
    }

    /// A temporary folder with a company default of the current account; `pruefmodus` takes the owner from the file itself.
    #[cfg(unix)]
    fn vorgabe_datei(name: &str, inhalt: &str) -> (std::path::PathBuf, std::path::PathBuf, u32) {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let wurzel =
            std::env::temp_dir().join(format!("braind-firma-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wurzel);
        std::fs::create_dir_all(&wurzel).expect("folder");
        std::fs::set_permissions(&wurzel, std::fs::Permissions::from_mode(0o755)).expect("mode");
        let datei = wurzel.join("firmenvorgabe.json");
        std::fs::write(&datei, inhalt).expect("file");
        std::fs::set_permissions(&datei, std::fs::Permissions::from_mode(0o644)).expect("mode");
        let uid = std::fs::metadata(&datei).expect("meta").uid();
        (wurzel, datei, uid)
    }

    #[cfg(unix)]
    #[test]
    fn the_admin_accounts_come_from_a_company_default_of_the_right_owner() {
        let (wurzel, datei, uid) = vorgabe_datei(
            "gut",
            r#"{"admins": ["anna", "_intern", "bert"], "leseklassen": []}"#,
        );
        let k = admin_konten(&datei, vorgabe_leser::Eigner::pruefmodus(uid)).expect("accounts");
        assert_eq!(k, konten(&["anna", "bert"]));
        let _ = std::fs::remove_dir_all(wurzel);
    }

    #[cfg(unix)]
    #[test]
    fn a_company_default_of_a_wrong_owner_or_a_missing_one_gives_no_admin_and_no_start() {
        let (wurzel, datei, uid) =
            vorgabe_datei("falsch", r#"{"admins": ["anna"], "leseklassen": []}"#);
        let fremd = vorgabe_leser::Eigner::pruefmodus(uid.wrapping_add(1));
        assert_eq!(
            admin_konten(&datei, fremd),
            Err(Startfehler::EinstellungenUngueltig)
        );
        let weg = wurzel.join("fehlt.json");
        assert_eq!(
            admin_konten(&weg, vorgabe_leser::Eigner::pruefmodus(uid)),
            Err(Startfehler::EinstellungenUngueltig)
        );
        let _ = std::fs::remove_dir_all(wurzel);
    }

    #[test]
    fn the_path_of_the_company_default_comes_from_the_configuration() {
        let k = gut().to_string();
        assert_eq!(
            firmenvorgabe_pfad(k.as_bytes()).expect("path"),
            std::path::PathBuf::from("/etc/werkbank/firmenvorgabe.json")
        );
        let mut w = gut();
        w["firmenvorgabe"] = json!("relativ/pfad");
        assert_eq!(
            firmenvorgabe_pfad(w.to_string().as_bytes()),
            Err(Startfehler::KonfigUngueltig)
        );
        assert!(
            lesen(&{
                let mut w = gut();
                w.as_object_mut().expect("object").remove("firmenvorgabe");
                w
            })
            .is_err()
        );
    }
}

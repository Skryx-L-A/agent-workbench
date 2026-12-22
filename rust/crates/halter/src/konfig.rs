//! `halter.json` (step 2 of the start): readable, strict JSON, closed form, no local server with a token on Linux and
//! macOS, and the role groups of section 2.3a resolved in `/etc/group` (contract section 2.3a, schema `$defs/konfig`):
//!
//! ```json
//! {"fassung":1,
//!  "konten":{"1000":{"person":null}},
//!  "rollen":{"bruecke":"wb-bruecke"},
//!  "ziele":{"copilot":{"host":"api.example.invalid","port":443,"tls":true,"praefix":"",
//!           "kopf":"authorization","vorsatz":"Bearer ","schluessel":"anmeldung.copilot","pfade":["GET /*"]}},
//!  "server":{},
//!  "kids":{}}
//! ```
//!
//! `server` entries carry `host`, `port`, `tls`, `pfad`, `kopf`, `vorsatz`, `schluessel` (`mcp.*`), `freigabe`,
//! `werkzeuge` (`lesen`, `umkehrbar` or `unumkehrbar`; alt `lesend` and `schreibend`, section 15.2) and `lokal`; a local
//! server (`lokal: true`) holds its token in its environment and is refused under Linux and macOS (section 2.1). `tls: false` is allowed only for a loopback host.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::b64;
use crate::form::{self, ist_kennung, ist_name};
use crate::json;
use crate::pruefung::{Klasse, Rolle, ServerRegel, ZielRegel};

/// Largest `halter.json` in bytes.
pub const GROESSE_MAX: usize = 1 << 20;

/// Address and key head of a target or server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adresse {
    /// Host name or loopback address.
    pub host: String,
    /// TCP port.
    pub port: u16,
    /// TLS with the truststore of the system.
    pub tls: bool,
    /// Head name of the key, `^[a-z0-9-]{1,64}$`.
    pub kopf: String,
    /// Text before the value in that head, printable ASCII.
    pub vorsatz: String,
}

/// A model target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ziel {
    /// Address.
    pub adresse: Adresse,
    /// Path prefix before every path of a request (`""` or a path without `/` at the end).
    pub praefix: String,
    /// Secret and path rules.
    pub regel: ZielRegel,
    /// The switch of the first start (`erststart_antwortform`, section 4): exact rules `<METHODE> <pfad>` whose answer
    /// form the holder writes to the journal ([`crate::antwortform`]); empty without the switch, then no diagnosis.
    pub antwortform: Vec<String>,
}

/// Most rules in `erststart_antwortform` of a target.
pub const ANTWORTFORM_MAX: usize = 8;

/// A remote MCP server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    /// Address.
    pub adresse: Adresse,
    /// Path of the endpoint.
    pub pfad: String,
    /// Secret, release option and classes.
    pub regel: ServerRegel,
    /// A local server with a token in its environment (`lokal: true`): refused under Linux and macOS, allowed under Windows
    /// (section 2.2a), where it runs as a child of the holder under the service account.
    pub lokal: bool,
}

/// The configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Konfig {
    /// Allowed accounts with the pseudonym of their person (`None` if none is known).
    pub konten: BTreeMap<String, Option<String>>,
    /// Role groups: role to the name of its group (section 2.3a); two roles never share a group.
    pub rollen: BTreeMap<Rolle, String>,
    /// Model targets.
    pub ziele: BTreeMap<String, Ziel>,
    /// MCP servers.
    pub server: BTreeMap<String, Server>,
    /// Public keys of the decision point per `kid`.
    pub kids: BTreeMap<String, [u8; 32]>,
    /// The block `git` (contract `rust/spec/git-adapter/README.md`, section 4); empty without the key `git`.
    pub git: crate::git::Konfig,
}

impl Konfig {
    /// Whether this is the start form of section 2.2a ("Startkonfiguration"): all five objects empty. Under Windows the holder
    /// then makes no pipe and serves nobody; [`lesen_als`] takes an empty `konten` under Windows only in this form.
    #[must_use]
    pub fn ist_startform(&self) -> bool {
        self.konten.is_empty()
            && self.rollen.is_empty()
            && self.ziele.is_empty()
            && self.server.is_empty()
            && self.kids.is_empty()
    }
}

fn obj<'a>(v: &'a Value, felder: &[&str]) -> Option<&'a Map<String, Value>> {
    let o = v.as_object()?;
    (o.len() == felder.len() && felder.iter().all(|f| o.contains_key(*f))).then_some(o)
}

fn text<'a>(o: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    o.get(k)?.as_str()
}

fn druckbar(t: &str, max: usize) -> bool {
    t.len() <= max && t.bytes().all(|c| (0x20..=0x7e).contains(&c))
}

fn kopfname(t: &str) -> bool {
    (1..=64).contains(&t.len())
        && t.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn loopback(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "::1" | "localhost")
}

fn adresse(o: &Map<String, Value>) -> Option<Adresse> {
    let host = text(o, "host")?;
    let host_ok = (1..=253).contains(&host.len())
        && host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b':'));
    let port = u16::try_from(o.get("port")?.as_u64()?)
        .ok()
        .filter(|p| *p > 0)?;
    let tls = o.get("tls")?.as_bool()?;
    let kopf = text(o, "kopf")?;
    let vorsatz = text(o, "vorsatz")?;
    let kopf_ok = kopfname(kopf)
        && (matches!(kopf, "authorization" | "x-api-key" | "api-key")
            || !form::KOPF_VERBOTEN.contains(&kopf));
    (host_ok && (tls || loopback(host)) && kopf_ok && druckbar(vorsatz, 64)).then(|| Adresse {
        host: host.to_owned(),
        port,
        tls,
        kopf: kopf.to_owned(),
        vorsatz: vorsatz.to_owned(),
    })
}

fn regel_ok(r: &str) -> bool {
    let Some((m, p)) = r.split_once(' ') else {
        return false;
    };
    if !matches!(m, "GET" | "POST") || !p.starts_with('/') || p.len() > 512 {
        return false;
    }
    let segmente: Vec<&str> = p[1..].split('/').collect();
    segmente.iter().enumerate().all(|(i, s)| {
        if *s == "*" {
            return i + 1 == segmente.len();
        }
        let letzter = i + 1 == segmente.len();
        (letzter && s.is_empty())
            || (!s.is_empty()
                && *s != "."
                && *s != ".."
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'~' | b'-')))
    })
}

const ZIEL_FELDER: [&str; 9] = [
    "host",
    "port",
    "tls",
    "praefix",
    "kopf",
    "vorsatz",
    "schluessel",
    "pfade",
    "erststart_antwortform",
];

/// `erststart_antwortform` of a target: 1 to [`ANTWORTFORM_MAX`] exact rules (no `*`) without a double, each covered by
/// a rule of `pfade`; the switch never opens a path.
fn antwortform(v: &Value, pfade: &[String]) -> Option<Vec<String>> {
    let liste = v.as_array()?;
    let mut regeln: Vec<String> = Vec::new();
    for r in liste {
        let r = r.as_str()?;
        let (m, p) = r.split_once(' ')?;
        if !regel_ok(r)
            || p.contains('*')
            || regeln.iter().any(|x| x == r)
            || !pfade.iter().any(|x| crate::pruefung::regel_passt(x, m, p))
        {
            return None;
        }
        regeln.push(r.to_owned());
    }
    (1..=ANTWORTFORM_MAX)
        .contains(&regeln.len())
        .then_some(regeln)
}

fn ziel(v: &Value) -> Option<Ziel> {
    // the ninth field is the switch of the first start and optional; the other eight are required
    let mit = v.get("erststart_antwortform").is_some();
    let o = obj(v, &ZIEL_FELDER[..if mit { 9 } else { 8 }])?;
    let praefix = text(o, "praefix")?;
    let praefix_ok = praefix.is_empty()
        || (form::pfad_form(praefix)
            && !praefix.ends_with('/')
            && !crate::pruefung::pfad_unsicher(praefix));
    let schluessel = text(o, "schluessel")?;
    let art_ok = schluessel.starts_with("modell.") || schluessel.starts_with("anmeldung.");
    let pfade: Vec<String> = o
        .get("pfade")?
        .as_array()?
        .iter()
        .map(|r| r.as_str().filter(|r| regel_ok(r)).map(str::to_owned))
        .collect::<Option<_>>()?;
    if !(praefix_ok && ist_name(schluessel) && art_ok && (1..=32).contains(&pfade.len())) {
        return None;
    }
    let antwortform = match o.get("erststart_antwortform") {
        Some(a) => antwortform(a, &pfade)?,
        None => Vec::new(),
    };
    Some(Ziel {
        adresse: adresse(o)?,
        praefix: praefix.to_owned(),
        regel: ZielRegel {
            schluessel: schluessel.to_owned(),
            pfade,
        },
        antwortform,
    })
}

/// A failure of `halter.json`: [`Fehler::Lokal`] is the case of a local server with a token (still exit 78).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fehler {
    /// Not valid.
    Form,
    /// A local server with a token, not allowed on Linux and macOS.
    Lokal,
}

fn server(v: &Value) -> Result<Server, Fehler> {
    let o = obj(
        v,
        &[
            "host",
            "port",
            "tls",
            "pfad",
            "kopf",
            "vorsatz",
            "schluessel",
            "freigabe",
            "werkzeuge",
            "lokal",
        ],
    )
    .ok_or(Fehler::Form)?;
    let lokal = o
        .get("lokal")
        .and_then(Value::as_bool)
        .ok_or(Fehler::Form)?;
    let pfad = text(o, "pfad").ok_or(Fehler::Form)?;
    let schluessel = text(o, "schluessel").ok_or(Fehler::Form)?;
    let freigabe = o
        .get("freigabe")
        .and_then(Value::as_bool)
        .ok_or(Fehler::Form)?;
    let mut werkzeuge = BTreeMap::new();
    for (w, k) in o
        .get("werkzeuge")
        .and_then(Value::as_object)
        .ok_or(Fehler::Form)?
    {
        let k = match k.as_str() {
            Some("lesen" | "lesend") => Klasse::Lesen,
            Some("umkehrbar") => Klasse::Umkehrbar,
            Some("unumkehrbar" | "schreibend") => Klasse::Unumkehrbar,
            _ => return Err(Fehler::Form),
        };
        werkzeuge.insert(w.clone(), k);
    }
    if !form::pfad_form(pfad)
        || crate::pruefung::pfad_unsicher(pfad)
        || !ist_name(schluessel)
        || !schluessel.starts_with("mcp.")
    {
        return Err(Fehler::Form);
    }
    Ok(Server {
        adresse: adresse(o).ok_or(Fehler::Form)?,
        pfad: pfad.to_owned(),
        regel: ServerRegel {
            schluessel: schluessel.to_owned(),
            freigabe,
            werkzeuge,
        },
        lokal,
    })
}

/// A group name as section 2.3a allows it: `^[a-z_][a-z0-9_-]{0,31}$`.
#[must_use]
pub fn gruppenname(g: &str) -> bool {
    let b = g.as_bytes();
    (1..=32).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0] == b'_')
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
}

/// The password fields of `/etc/group` that let nobody take the group with `newgrp` without membership.
const GRUPPE_PASSWORT_OK: [&str; 4] = ["x", "!", "*", ""];

/// The lines of a file in the form of `/etc/group` or `/etc/passwd` with exactly `n` fields; other lines do not count.
fn felder(text: &str, n: usize) -> impl Iterator<Item = Vec<&str>> {
    text.split('\n')
        .filter(|z| !z.is_empty())
        .map(|z| z.split(':').collect::<Vec<_>>())
        .filter(move |f| f.len() == n)
}

/// Section 2.3a, the role groups at the start: each group of `rollen` stands exactly once in `group`, its gid is a
/// number other than 0, no two roles share a gid, the group has no member and no password, and it is the primary group
/// of no account of `konten` in `passwd`. The result maps the gid to the role.
///
/// # Errors
/// [`Fehler::Form`] for the first broken rule.
pub fn rollengruppen(
    k: &Konfig,
    group: &str,
    passwd: &str,
) -> Result<BTreeMap<u32, Rolle>, Fehler> {
    let mut gids = BTreeMap::new();
    for (rolle, name) in &k.rollen {
        let mut treffer = felder(group, 4).filter(|f| f[0] == name);
        let (Some(f), None) = (treffer.next(), treffer.next()) else {
            return Err(Fehler::Form);
        };
        let gid = Some(f[2])
            .filter(|g| !g.is_empty() && g.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|g| g.parse::<u32>().ok())
            .filter(|g| *g != 0)
            .ok_or(Fehler::Form)?;
        // every line of an account of konten counts, also a second line of the same uid
        let hauptgruppe = felder(passwd, 7)
            .any(|f| k.konten.contains_key(f[2]) && f[3].parse::<u32>().ok() == Some(gid));
        if !f[3].is_empty()
            || !GRUPPE_PASSWORT_OK.contains(&f[1])
            || hauptgruppe
            || gids.insert(gid, *rolle).is_some()
        {
            return Err(Fehler::Form);
        }
    }
    Ok(gids)
}

/// Step 2 of the start without the file checks: the bytes of `halter.json` are valid, the own uid stands in `konten`,
/// and the role groups resolve after section 2.3a against the texts of `/etc/group` and `/etc/passwd`.
///
/// # Errors
/// [`Fehler`] of [`lesen`], else [`Fehler::Form`].
pub fn fuer_start(
    bytes: &[u8],
    eigene_uid: u32,
    group: &str,
    passwd: &str,
) -> Result<(Konfig, BTreeMap<u32, Rolle>), Fehler> {
    let k = lesen(bytes)?;
    if !k.konten.contains_key(&eigene_uid.to_string()) {
        return Err(Fehler::Form);
    }
    let gruppen = rollengruppen(&k, group, passwd)?;
    Ok((k, gruppen))
}

/// The form of `halter.json`: Linux (section 2.3a, schema `$defs/konfig`) or Windows (section 2.2a, schema `$defs/konfig_windows`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plattform {
    /// Keys of `konten` are uids, `rollen` names groups for `hub`, `bruecke` and `oberflaeche`, a local server is refused.
    Linux,
    /// Keys of `konten` are SIDs of persons (at most [`KONTEN_MAX_WINDOWS`]), `rollen` names virtual service accounts for `hub` and
    /// `bruecke` only, a local server is allowed.
    Windows,
}

/// Most entries of `konten` under Windows (section 2.2a): each account is one permission of the pipe, which takes at most 64, and the
/// two service accounts of `rollen` take two of them.
pub const KONTEN_MAX_WINDOWS: usize = 62;

/// Reads the bytes of `halter.json` in the Linux form (section 2.3a).
///
/// # Errors
/// [`Fehler`] for any break of the closed form.
pub fn lesen(bytes: &[u8]) -> Result<Konfig, Fehler> {
    lesen_als(bytes, Plattform::Linux)
}

/// A key of `konten` under Linux: a uid as decimal text without a leading zero (but `0`), at most `u32::MAX`.
fn uid_text(k: &str) -> bool {
    // at most 10 digits follows from the rest: without a leading zero, 11 digits are above u32::MAX (10 digits), so a rule
    // of its own could never refuse a key the others let pass
    !k.is_empty()
        && k.bytes().all(|c| c.is_ascii_digit())
        && !(k.len() > 1 && k.starts_with('0'))
        && k.parse::<u32>().is_ok()
}

/// One number of a SID of a person: 1 to 10 digits, no leading zero but `0` alone, at most 4294967295.
fn teilzahl(t: &str) -> bool {
    uid_text(t)
}

/// A key of `konten` under Windows (section 2.2a): `S-1-5-21-` (a local or a domain account) or `S-1-12-1-` (an account of Entra
/// ID), then exactly four numbers of [`teilzahl`].
#[must_use]
pub fn personen_sid(k: &str) -> bool {
    let rest = k
        .strip_prefix("S-1-5-21-")
        .or_else(|| k.strip_prefix("S-1-12-1-"));
    rest.is_some_and(|r| {
        let teile: Vec<&str> = r.split('-').collect();
        teile.len() == 4 && teile.iter().all(|t| teilzahl(t))
    })
}

/// A value of `rollen` under Windows (section 2.2a): the name of a virtual service account, `^NT SERVICE\\wb-[a-z0-9-]{1,32}$`.
#[must_use]
pub fn dienstname(n: &str) -> bool {
    n.strip_prefix("NT SERVICE\\wb-").is_some_and(|r| {
        (1..=32).contains(&r.len())
            && r.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    })
}

/// The top level of `halter.json`: exactly the six keys, or seven with the optional block `git` (contract
/// `rust/spec/git-adapter/README.md`, section 4), and that block read.
fn mit_git(wert: &Value) -> Result<(&Map<String, Value>, crate::git::Konfig), Fehler> {
    let felder = [
        "fassung", "konten", "rollen", "ziele", "server", "kids", "git",
    ];
    let n = if wert.get("git").is_some() { 7 } else { 6 };
    let o = obj(wert, &felder[..n]).ok_or(Fehler::Form)?;
    let git = match o.get("git") {
        Some(g) => crate::git::Konfig::aus_wert(g).map_err(|_| Fehler::Form)?,
        None => crate::git::Konfig::default(),
    };
    Ok((o, git))
}

/// Reads the bytes of `halter.json` in the form of `plattform`.
///
/// # Errors
/// [`Fehler`] for any break of the closed form; [`Fehler::Lokal`] for a local server under Linux.
pub fn lesen_als(bytes: &[u8], plattform: Plattform) -> Result<Konfig, Fehler> {
    if bytes.len() > GROESSE_MAX {
        return Err(Fehler::Form);
    }
    let wert = json::streng_lesen(bytes).ok_or(Fehler::Form)?;
    let (o, git) = mit_git(&wert)?;
    if o.get("fassung").and_then(Value::as_u64) != Some(1) || !o["fassung"].is_u64() {
        return Err(Fehler::Form);
    }
    let windows = plattform == Plattform::Windows;
    let mut konten = BTreeMap::new();
    let alle_konten = o["konten"].as_object().ok_or(Fehler::Form)?;
    if windows && alle_konten.len() > KONTEN_MAX_WINDOWS {
        return Err(Fehler::Form);
    }
    for (k, v) in alle_konten {
        let e = obj(v, &["person"]).ok_or(Fehler::Form)?;
        let person = match &e["person"] {
            Value::Null => None,
            Value::String(p)
                if p.strip_prefix("ps_").is_some_and(|h| {
                    h.len() == 32
                        && h.bytes()
                            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
                }) =>
            {
                Some(p.clone())
            }
            _ => return Err(Fehler::Form),
        };
        let form = if windows {
            personen_sid(k)
        } else {
            uid_text(k)
        };
        if !form {
            return Err(Fehler::Form);
        }
        konten.insert(k.clone(), person);
    }
    let mut rollen = BTreeMap::new();
    for (r, name) in o["rollen"].as_object().ok_or(Fehler::Form)? {
        let rolle = Rolle::aus_text(r).ok_or(Fehler::Form)?;
        let name = name.as_str().ok_or(Fehler::Form)?;
        // under Windows the role `oberflaeche` follows from `konten` and has no key (section 2.2a); two roles at one service are
        // refused when their names resolve (rule 3 of "Dienstnamen beim Start")
        let gut = if windows {
            rolle != Rolle::Oberflaeche && dienstname(name)
        } else {
            gruppenname(name) && !rollen.values().any(|g| g == name)
        };
        if !gut {
            return Err(Fehler::Form);
        }
        rollen.insert(rolle, name.to_owned());
    }
    let mut ziele = BTreeMap::new();
    for (n, v) in o["ziele"].as_object().ok_or(Fehler::Form)? {
        if !ist_kennung(n) {
            return Err(Fehler::Form);
        }
        ziele.insert(n.clone(), ziel(v).ok_or(Fehler::Form)?);
    }
    let mut alle_server = BTreeMap::new();
    let mut lokal = false;
    for (n, v) in o["server"].as_object().ok_or(Fehler::Form)? {
        if !ist_kennung(n) {
            return Err(Fehler::Form);
        }
        let s = server(v)?;
        lokal |= s.lokal;
        alle_server.insert(n.clone(), s);
    }
    let mut kids = BTreeMap::new();
    for (k, v) in o["kids"].as_object().ok_or(Fehler::Form)? {
        let b = v.as_str().and_then(b64::dekodieren).ok_or(Fehler::Form)?;
        if !ist_kennung(k) {
            return Err(Fehler::Form);
        }
        kids.insert(
            k.clone(),
            <[u8; 32]>::try_from(b).map_err(|_| Fehler::Form)?,
        );
    }
    if lokal && !windows {
        return Err(Fehler::Lokal);
    }
    let k = Konfig {
        konten,
        rollen,
        ziele,
        server: alle_server,
        kids,
        git,
    };
    // under Windows an empty `konten` is the start form only: all five objects empty (section 2.2a, "Startkonfiguration");
    // every other file without an account is a fault of the configuration
    if windows && k.konten.is_empty() && !k.ist_startform() {
        return Err(Fehler::Form);
    }
    Ok(k)
}

/// The prefix of the SID of every virtual service account.
const DIENST_PRAEFIX: &str = "S-1-5-80-";

/// Section 2.2a, "Dienstnamen beim Start": each value of `rollen` resolves with `aufloesen` (under Windows `winsys::konto_sid`,
/// `LookupAccountNameW`) to the text of a SID. Refused (rules 1 to 5): a name that does not resolve, a SID without `S-1-5-80-`, two
/// roles at one SID, the own SID `eigen` of the holder, a SID of `konten`. The result maps the SID to the role; nothing else of the
/// name is kept.
///
/// # Errors
/// [`Fehler::Form`] for the first broken rule.
pub fn dienstrollen(
    k: &Konfig,
    eigen: &str,
    aufloesen: impl Fn(&str) -> Option<String>,
) -> Result<BTreeMap<String, Rolle>, Fehler> {
    let mut sids = BTreeMap::new();
    for (rolle, name) in &k.rollen {
        let sid = aufloesen(name).ok_or(Fehler::Form)?;
        if !sid.starts_with(DIENST_PRAEFIX)
            || sid == eigen
            || k.konten.contains_key(&sid)
            || sids.insert(sid, *rolle).is_some()
        {
            return Err(Fehler::Form);
        }
    }
    Ok(sids)
}

/// Step 2 of the start under Windows without the checks of file and folders: the bytes of `halter.json` have the Windows form
/// (section 2.2a), and the names of the roles resolve after [`dienstrollen`] against the own SID `eigen`.
///
/// # Errors
/// [`Fehler`] of [`lesen_als`] or [`dienstrollen`].
pub fn fuer_start_windows(
    bytes: &[u8],
    eigen: &str,
    aufloesen: impl Fn(&str) -> Option<String>,
) -> Result<(Konfig, BTreeMap<String, Rolle>), Fehler> {
    let k = lesen_als(bytes, Plattform::Windows)?;
    let rollen = dienstrollen(&k, eigen, aufloesen)?;
    Ok((k, rollen))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUT: &str = r#"{"fassung":1,"konten":{"1000":{"person":null}},"rollen":{"bruecke":"wb-bruecke"},"ziele":{"copilot":{"host":"api.example.invalid","port":443,"tls":true,"praefix":"","kopf":"authorization","vorsatz":"Bearer ","schluessel":"anmeldung.copilot","pfade":["GET /*","GET /copilot_internal/*","POST /chat/completions"]}},"server":{},"kids":{}}"#;

    #[test]
    fn gute_konfig() {
        let k = lesen(GUT.as_bytes()).expect("valid");
        assert_eq!(
            k.rollen.get(&Rolle::Bruecke).map(String::as_str),
            Some("wb-bruecke")
        );
        assert_eq!(k.ziele["copilot"].regel.pfade.len(), 3);
    }

    #[test]
    fn falsche_konfig() {
        for (alt, neu) in [
            (r#""fassung":1"#, r#""fassung":2"#),
            (r#""tls":true"#, r#""tls":false"#),
            (r#""GET /*","#, r#""GET /a/../b","#),
            (r#""GET /*","#, r#""GET /*/x","#),
            (r#""kids":{}"#, r#""kids":{},"zusatz":1"#),
            (r#""anmeldung.copilot""#, r#""mcp.copilot""#),
            (r#""1000""#, r#""-1""#),
            (r#""bruecke""#, r#""agent""#),
            (r#""kopf":"authorization""#, r#""kopf":"cookie""#),
        ] {
            let t = GUT.replacen(alt, neu, 1);
            assert_ne!(t, GUT);
            assert_eq!(lesen(t.as_bytes()), Err(Fehler::Form), "{neu}");
        }
        let doppelt = GUT.replacen(r#""server":{}"#, r#""server":{},"server":{}"#, 1);
        assert_eq!(lesen(doppelt.as_bytes()), Err(Fehler::Form));
    }

    fn mit(alt: &str, neu: &str) -> Result<Konfig, Fehler> {
        let t = GUT.replacen(alt, neu, 1);
        assert_ne!(t, GUT, "{alt}");
        lesen(t.as_bytes())
    }

    const SERVER: &str = r#""server":{"x":{"host":"mcp.example.invalid","port":443,"tls":true,"pfad":"/mcp","kopf":"authorization","vorsatz":"Bearer ","schluessel":"mcp.x","freigabe":true,"werkzeuge":{"a":"lesend","b":"schreibend"},"lokal":false}}"#;

    #[test]
    fn jede_grenze_einzeln() {
        let gut = |alt: &str, neu: &str| assert!(mit(alt, neu).is_ok(), "{neu}");
        let schlecht = |alt: &str, neu: &str| assert_eq!(mit(alt, neu), Err(Fehler::Form), "{neu}");
        // the uid of an account: digits only; `+5` would pass `parse::<u32>` alone
        schlecht(r#""konten":{"1000""#, r#""konten":{"+1000""#);
        schlecht(r#""konten":{"1000""#, r#""konten":{"+5""#);
        gut(r#""port":443"#, r#""port":65535"#);
        gut(r#""port":443"#, r#""port":1"#);
        schlecht(r#""port":443"#, r#""port":0"#);
        schlecht(r#""port":443"#, r#""port":65536"#);
        schlecht(r#""port":443"#, r#""port":"443""#);
        gut(r#""host":"api.example.invalid""#, r#""host":"::1""#);
        schlecht(r#""host":"api.example.invalid""#, r#""host":"a b""#);
        schlecht(r#""host":"api.example.invalid""#, r#""host":"a/b""#);
        schlecht(r#""host":"api.example.invalid""#, r#""host":"""#);
        schlecht(
            r#""host":"api.example.invalid""#,
            &format!(r#""host":"{}""#, "a".repeat(254)),
        );
        gut(
            r#""host":"api.example.invalid""#,
            &format!(r#""host":"{}""#, "a".repeat(253)),
        );
        gut(
            r#""host":"api.example.invalid","port":443,"tls":true"#,
            r#""host":"127.0.0.1","port":443,"tls":false"#,
        );
        gut(r#""kopf":"authorization""#, r#""kopf":"x-api-key""#);
        gut(r#""kopf":"authorization""#, r#""kopf":"x-token""#);
        schlecht(r#""kopf":"authorization""#, r#""kopf":"X-Token""#);
        schlecht(r#""kopf":"authorization""#, r#""kopf":"""#);
        schlecht(
            r#""kopf":"authorization""#,
            &format!(r#""kopf":"{}""#, "a".repeat(65)),
        );
        schlecht(r#""kopf":"authorization""#, r#""kopf":"host""#);
        gut(
            r#""vorsatz":"Bearer ""#,
            &format!(r#""vorsatz":"{}""#, "v".repeat(64)),
        );
        schlecht(
            r#""vorsatz":"Bearer ""#,
            &format!(r#""vorsatz":"{}""#, "v".repeat(65)),
        );
        schlecht(r#""vorsatz":"Bearer ""#, r#""vorsatz":"a""#);
        gut(r#""praefix":"""#, r#""praefix":"/api/v1""#);
        schlecht(r#""praefix":"""#, r#""praefix":"/api/""#);
        schlecht(r#""praefix":"""#, r#""praefix":"api""#);
        schlecht(r#""praefix":"""#, r#""praefix":"/a/../b""#);
        schlecht(r#""anmeldung.copilot""#, r#""anmeldung.Copilot""#);
        gut(r#""anmeldung.copilot""#, r#""modell.copilot""#);
        gut(r#""GET /*","#, r#""GET /a/","#);
        gut(r#""GET /*","#, r#""POST /a/b-c.d_e~f","#);
        schlecht(r#""GET /*","#, r#""PUT /a","#);
        schlecht(r#""GET /*","#, r#""GET a","#);
        schlecht(r#""GET /*","#, r#""GET /a b","#);
        schlecht(r#""GET /*","#, r#""GET /a/./b","#);
        schlecht(r#""GET /*","#, r#""GET /a//b","#);
        schlecht(r#""GET /*","#, r#""GET /a%2e","#);
        schlecht(r#""GET /*","#, &format!(r#""GET /{}","#, "a".repeat(512)));
        gut(r#""GET /*","#, &format!(r#""GET /{}","#, "a".repeat(511)));
        let viele: Vec<String> = (0..32).map(|i| format!(r#""GET /p{i}""#)).collect();
        gut(
            r#""pfade":["GET /*","GET /copilot_internal/*","POST /chat/completions"]"#,
            &format!(r#""pfade":[{}]"#, viele.join(",")),
        );
        let zu_viele: Vec<String> = (0..33).map(|i| format!(r#""GET /p{i}""#)).collect();
        schlecht(
            r#""pfade":["GET /*","GET /copilot_internal/*","POST /chat/completions"]"#,
            &format!(r#""pfade":[{}]"#, zu_viele.join(",")),
        );
        schlecht(
            r#""pfade":["GET /*","GET /copilot_internal/*","POST /chat/completions"]"#,
            r#""pfade":[]"#,
        );
        schlecht(r#""copilot":{"#, r#""Copilot":{"#);
        // accounts and persons
        gut(
            r#""1000":{"person":null}"#,
            &format!(r#""4294967295":{{"person":"ps_{}"}}"#, "a1".repeat(16)),
        );
        schlecht(
            r#""1000":{"person":null}"#,
            r#""4294967296":{"person":null}"#,
        );
        schlecht(
            r#""1000":{"person":null}"#,
            r#""12345678901":{"person":null}"#,
        );
        schlecht(r#""1000":{"person":null}"#, r#""":{"person":null}"#);
        schlecht(
            r#""1000":{"person":null}"#,
            &format!(r#""1000":{{"person":"ps_{}"}}"#, "A1".repeat(16)),
        );
        schlecht(
            r#""1000":{"person":null}"#,
            &format!(r#""1000":{{"person":"ps_{}"}}"#, "a1".repeat(15)),
        );
        schlecht(r#""1000":{"person":null}"#, r#""1000":{"person":1}"#);
        // role groups (section 2.3a)
        gut(
            r#""bruecke":"wb-bruecke""#,
            r#""bruecke":"wb-bruecke","hub":"wb-hub","oberflaeche":"_wb_o-1""#,
        );
        gut(r#""wb-bruecke""#, &format!(r#""{}""#, "a".repeat(32)));
        schlecht(r#""wb-bruecke""#, &format!(r#""{}""#, "a".repeat(33)));
        schlecht(r#""wb-bruecke""#, r#""""#);
        schlecht(r#""wb-bruecke""#, r#""Wb-bruecke""#);
        schlecht(r#""wb-bruecke""#, r#""1wb""#);
        schlecht(r#""wb-bruecke""#, r#""-wb""#);
        schlecht(r#""wb-bruecke""#, r#""wb.bruecke""#);
        schlecht(r#""wb-bruecke""#, r#""wb bruecke""#);
        schlecht(
            r#""wb-bruecke""#,
            r#"["/usr/lib/werkbank/werkbank-modellweg"]"#,
        );
        schlecht(r#""wb-bruecke""#, "1");
        schlecht(
            r#""bruecke":"wb-bruecke""#,
            r#""bruecke":"wb-bruecke","hub":"wb-bruecke""#,
        );
        gut(r#""rollen":{"bruecke":"wb-bruecke"}"#, r#""rollen":{}"#);
        // accounts without a leading zero
        gut(r#""1000":{"person":null}"#, r#""0":{"person":null}"#);
        schlecht(r#""1000":{"person":null}"#, r#""01000":{"person":null}"#);
        schlecht(r#""1000":{"person":null}"#, r#""00":{"person":null}"#);
        schlecht(r#""1000":{"person":null}"#, r#""+1000":{"person":null}"#);
        // keys of the decision point
        gut(
            r#""kids":{}"#,
            r#""kids":{"stelle-mcp-1":"qvy5SgFhefK2a9hsceqk+MJ5evYpEJTTdGpqO3O85VY="}"#,
        );
        schlecht(
            r#""kids":{}"#,
            r#""kids":{"Stelle":"qvy5SgFhefK2a9hsceqk+MJ5evYpEJTTdGpqO3O85VY="}"#,
        );
        schlecht(r#""kids":{}"#, r#""kids":{"k":"AAAA"}"#);
        // servers
        gut(r#""server":{}"#, SERVER);
        let s =
            |alt: &str, neu: &str| GUT.replacen(r#""server":{}"#, &SERVER.replacen(alt, neu, 1), 1);
        for (alt, neu) in [
            (r#""pfad":"/mcp""#, r#""pfad":"mcp""#),
            (r#""pfad":"/mcp""#, r#""pfad":"/a/../b""#),
            (r#""schluessel":"mcp.x""#, r#""schluessel":"modell.x""#),
            (r#""schluessel":"mcp.x""#, r#""schluessel":"mcp.X""#),
            (r#""lesend""#, r#""lesbar""#),
            (r#""lesend""#, r#""Lesen""#),
            (r#""freigabe":true"#, r#""freigabe":1"#),
            (r#""lokal":false"#, r#""lokal":0"#),
            (r#""tls":true"#, r#""tls":false"#),
        ] {
            assert_eq!(lesen(s(alt, neu).as_bytes()), Err(Fehler::Form), "{neu}");
        }
        let k = lesen(s("", "").as_bytes()).expect("server");
        assert_eq!(k.server["x"].regel.werkzeuge.len(), 2);
        // section 15.2: the three classes, and the old names as synonyms
        for (wert, klasse) in [
            ("lesen", Klasse::Lesen),
            ("lesend", Klasse::Lesen),
            ("umkehrbar", Klasse::Umkehrbar),
            ("unumkehrbar", Klasse::Unumkehrbar),
            ("schreibend", Klasse::Unumkehrbar),
        ] {
            let k = lesen(s(r#""lesend""#, &format!("\"{wert}\"")).as_bytes()).expect(wert);
            assert_eq!(k.server["x"].regel.werkzeuge["a"], klasse, "{wert}");
        }
        assert!(k.server["x"].regel.freigabe);
        let gross = format!("{}{}", GUT, " ".repeat(GROESSE_MAX));
        assert_eq!(lesen(gross.as_bytes()), Err(Fehler::Form));
        let genau = format!("{}{}", GUT, " ".repeat(GROESSE_MAX - GUT.len()));
        assert!(lesen(genau.as_bytes()).is_ok());
    }

    #[test]
    fn lokaler_server_ist_eigener_fehler() {
        let s = r#""server":{"x":{"host":"127.0.0.1","port":9,"tls":false,"pfad":"/mcp","kopf":"authorization","vorsatz":"Bearer ","schluessel":"mcp.x","freigabe":true,"werkzeuge":{},"lokal":true}}"#;
        let t = GUT.replacen(r#""server":{}"#, s, 1);
        assert_eq!(lesen(t.as_bytes()), Err(Fehler::Lokal));
        let t = t.replacen(r#""lokal":true"#, r#""lokal":false"#, 1);
        assert!(lesen(t.as_bytes()).is_ok());
    }

    /// The switch of the first start: optional, exact rules covered by `pfade`, 1 to 8 without a double; it never opens
    /// a path. Without it the list is empty (no diagnosis).
    #[test]
    fn erststart_antwortform_nur_genau_und_gedeckt() {
        assert_eq!(
            lesen(GUT.as_bytes()).expect("valid").ziele["copilot"]
                .antwortform
                .len(),
            0
        );
        let mit = |liste: &str| {
            let t = GUT.replacen(
                r#""pfade":["#,
                &format!(r#""erststart_antwortform":{liste},"pfade":["#),
                1,
            );
            assert_ne!(t, GUT);
            lesen(t.as_bytes())
        };
        let k = mit(r#"["POST /chat/completions","GET /models"]"#).expect("valid");
        assert_eq!(
            k.ziele["copilot"].antwortform,
            ["POST /chat/completions", "GET /models"]
        );
        // a path in a subtree of `pfade` is covered
        assert!(mit(r#"["GET /copilot_internal/user"]"#).is_ok());
        let acht: Vec<String> = (0..ANTWORTFORM_MAX)
            .map(|i| format!("\"GET /p{i}\""))
            .collect();
        assert!(mit(&format!("[{}]", acht.join(","))).is_ok());
        for falsch in [
            "[]".to_owned(),
            format!("[{},\"GET /p9\"]", acht.join(",")),
            r#"["POST /auto"]"#.to_owned(),
            r#"["POST /models"]"#.to_owned(),
            r#"["GET /*"]"#.to_owned(),
            r#"["GET /copilot_internal/*"]"#.to_owned(),
            r#"["GET /models","GET /models"]"#.to_owned(),
            r#"["PUT /models"]"#.to_owned(),
            r#"["GET models"]"#.to_owned(),
            r#"["GET /a/../b"]"#.to_owned(),
            r#"["GET"]"#.to_owned(),
            "[1]".to_owned(),
            r#""GET /models""#.to_owned(),
            "null".to_owned(),
        ] {
            assert_eq!(mit(&falsch), Err(Fehler::Form), "{falsch}");
        }
        // only the first start knows the switch at a target, never at a server
        let s = GUT.replacen(
            r#""server":{}"#,
            &SERVER.replacen(
                r#""lokal":false"#,
                r#""lokal":false,"erststart_antwortform":["GET /models"]"#,
                1,
            ),
            1,
        );
        assert_eq!(lesen(s.as_bytes()), Err(Fehler::Form));
    }

    const GROUP: &str = "root:x:0:\nperson:x:1000:\nwb-hub:x:990:\nwb-bruecke:x:991:\n";
    const PASSWD: &str =
        "root:x:0:0:root:/root:/bin/sh\nperson:x:1000:1000::/srv/beispiel/person:/bin/sh\n";

    fn gruppen(rollen: &str, group: &str, passwd: &str) -> Result<BTreeMap<u32, Rolle>, Fehler> {
        let t = GUT.replacen(r#""rollen":{"bruecke":"wb-bruecke"}"#, rollen, 1);
        rollengruppen(&lesen(t.as_bytes()).expect("valid"), group, passwd)
    }

    #[test]
    fn rollengruppen_nach_den_fuenf_regeln() {
        let br = r#""rollen":{"bruecke":"wb-bruecke"}"#;
        assert_eq!(
            gruppen(br, GROUP, PASSWD),
            Ok(BTreeMap::from([(991, Rolle::Bruecke)]))
        );
        assert_eq!(
            gruppen(
                r#""rollen":{"bruecke":"wb-bruecke","hub":"wb-hub"}"#,
                GROUP,
                PASSWD
            ),
            Ok(BTreeMap::from([(990, Rolle::Hub), (991, Rolle::Bruecke)]))
        );
        assert_eq!(gruppen(r#""rollen":{}"#, "", ""), Ok(BTreeMap::new()));
        // passwords that let nobody in
        for pw in ["!", "*", ""] {
            let g = GROUP.replace("wb-bruecke:x:", &format!("wb-bruecke:{pw}:"));
            assert!(gruppen(br, &g, PASSWD).is_ok(), "{pw}");
        }
        // the primary group of an account outside konten does not count
        let p = format!("{PASSWD}dienst:x:1002:991::/srv/beispiel/d:/bin/sh\n");
        assert!(gruppen(br, GROUP, &p).is_ok());
        // lines of another form do not count
        assert!(gruppen(br, &format!("wb-bruecke:x\n{GROUP}"), PASSWD).is_ok());
        for (group, passwd, grund) in [
            (
                GROUP.replace("wb-bruecke:x:991:\n", ""),
                PASSWD.to_owned(),
                "missing",
            ),
            (
                format!("{GROUP}wb-bruecke:x:993:\n"),
                PASSWD.to_owned(),
                "twice",
            ),
            (GROUP.replace(":991:", ":0:"), PASSWD.to_owned(), "gid 0"),
            (
                GROUP.replace(":991:", ":99a:"),
                PASSWD.to_owned(),
                "gid no number",
            ),
            (GROUP.replace(":991:", "::"), PASSWD.to_owned(), "gid empty"),
            (
                GROUP.replace(":991:", ":4294967296:"),
                PASSWD.to_owned(),
                "gid too big",
            ),
            (
                GROUP.replace(":991:", ":+991:"),
                PASSWD.to_owned(),
                "gid with sign",
            ),
            (
                GROUP.replace(":991:", ":991:person"),
                PASSWD.to_owned(),
                "member",
            ),
            (
                GROUP.replace(":991:", ":991:anders"),
                PASSWD.to_owned(),
                "other member",
            ),
            (
                GROUP.replace("wb-bruecke:x:", "wb-bruecke:$6$a$b:"),
                PASSWD.to_owned(),
                "password",
            ),
            (
                GROUP.to_owned(),
                PASSWD.replace("1000:1000:", "1000:991:"),
                "primary group",
            ),
            (
                GROUP.to_owned(),
                format!("{PASSWD}person2:x:1000:991::/srv/beispiel/p:/bin/sh\n"),
                "primary group in a second line of the uid",
            ),
        ] {
            assert_eq!(gruppen(br, &group, &passwd), Err(Fehler::Form), "{grund}");
        }
        // two role groups with the same gid
        assert_eq!(
            gruppen(
                r#""rollen":{"bruecke":"wb-bruecke","hub":"wb-hub"}"#,
                &GROUP.replace(":990:", ":991:"),
                PASSWD
            ),
            Err(Fehler::Form)
        );
    }

    #[test]
    fn fuer_start_verlangt_die_eigene_uid() {
        assert!(fuer_start(GUT.as_bytes(), 1000, GROUP, PASSWD).is_ok());
        assert_eq!(
            fuer_start(GUT.as_bytes(), 1001, GROUP, PASSWD).map(|_| ()),
            Err(Fehler::Form)
        );
        assert_eq!(
            fuer_start(GUT.as_bytes(), 1000, "", PASSWD).map(|_| ()),
            Err(Fehler::Form)
        );
        assert_eq!(
            fuer_start(b"{}", 1000, GROUP, PASSWD).map(|_| ()),
            Err(Fehler::Form)
        );
    }

    const W_HALTER: &str = "S-1-5-80-286258773-1510758352-1102737213-2997315986-225928801";
    const W_HUB: &str = "S-1-5-80-2503549882-1562915473-1525734050-821470894-2025607611";
    const W_MW: &str = "S-1-5-80-3182365524-4227432959-46960747-2518925901-3894446873";
    const W_PERSON: &str = "S-1-5-21-1000-1000-1000-1001";

    fn w_text(konten: &str, rollen: &str) -> String {
        format!(
            r#"{{"fassung":1,"konten":{{{konten}}},"rollen":{{{rollen}}},"ziele":{{}},"server":{{}},"kids":{{}}}}"#
        )
    }

    fn w_gut() -> String {
        w_text(
            &format!(r#""{W_PERSON}":{{"person":null}}"#),
            r#""hub":"NT SERVICE\\wb-hub","bruecke":"NT SERVICE\\wb-modellweg""#,
        )
    }

    fn aufloesen(n: &str) -> Option<String> {
        match n {
            r"NT SERVICE\wb-halter" => Some(W_HALTER.to_owned()),
            r"NT SERVICE\wb-hub" => Some(W_HUB.to_owned()),
            r"NT SERVICE\wb-modellweg" => Some(W_MW.to_owned()),
            r"NT SERVICE\wb-person" => Some(W_PERSON.to_owned()),
            r"NT SERVICE\wb-lokal" => Some("S-1-5-19".to_owned()),
            _ => None,
        }
    }

    /// The Windows form: SIDs of persons as keys, names of services for hub and bridge; the names resolve to the SIDs of the
    /// services, and the result holds only SID to role.
    #[test]
    fn windows_form_gut() {
        let (k, rollen) =
            fuer_start_windows(w_gut().as_bytes(), W_HALTER, aufloesen).expect("valid");
        assert_eq!(k.konten.len(), 1);
        assert_eq!(
            rollen.into_iter().collect::<Vec<_>>(),
            [
                (W_HUB.to_owned(), Rolle::Hub),
                (W_MW.to_owned(), Rolle::Bruecke)
            ]
        );
        assert!(!k.ist_startform());
        // a person without a role of a service is valid
        let ohne_rollen = w_text(&format!(r#""{W_PERSON}":{{"person":null}}"#), "");
        let (k, rollen) =
            fuer_start_windows(ohne_rollen.as_bytes(), W_HALTER, aufloesen).expect("no roles");
        assert!(k.konten.len() == 1 && rollen.is_empty() && !k.ist_startform());
        // an empty konten is valid only in the start form, all five objects empty (section 2.2a, "Startkonfiguration");
        // alt: refused in every form
        let leer = w_text("", "");
        let (k, rollen) =
            fuer_start_windows(leer.as_bytes(), W_HALTER, aufloesen).expect("start form");
        assert!(k.ist_startform() && rollen.is_empty());
        assert_eq!(
            leer,
            r#"{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}"#
        );
        // the start form with one entry more is refused: a role, a target, a server, a key of the decision point
        let ziel = r#""copilot":{"host":"api.example.invalid","port":443,"tls":true,"praefix":"","kopf":"authorization","vorsatz":"Bearer ","schluessel":"anmeldung.copilot","pfade":["GET /*"]}"#;
        let server = r#""x":{"host":"mcp.example.invalid","port":443,"tls":true,"pfad":"/mcp","kopf":"authorization","vorsatz":"Bearer ","schluessel":"mcp.x","freigabe":true,"werkzeuge":{},"lokal":false}"#;
        let kid = format!(r#""stelle-1":"{}""#, b64::kodieren(&[7; 32]));
        let mit_rolle = w_text("", r#""hub":"NT SERVICE\\wb-hub""#);
        for (feld, eintrag) in [
            ("ziele", ziel.to_owned()),
            ("server", server.to_owned()),
            ("kids", kid),
        ] {
            let t = leer.replacen(
                &format!(r#""{feld}":{{}}"#),
                &format!(r#""{feld}":{{{eintrag}}}"#),
                1,
            );
            assert_ne!(t, leer, "{feld}");
            // the same entry next to a person is valid, so the refusal comes from the empty konten
            let mit_person = t.replacen(
                r#""konten":{}"#,
                &format!(r#""konten":{{"{W_PERSON}":{{"person":null}}}}"#),
                1,
            );
            assert!(
                fuer_start_windows(mit_person.as_bytes(), W_HALTER, aufloesen).is_ok(),
                "{feld}"
            );
            assert_eq!(
                fuer_start_windows(t.as_bytes(), W_HALTER, aufloesen).map(|_| ()),
                Err(Fehler::Form),
                "{feld}"
            );
        }
        assert_eq!(
            fuer_start_windows(mit_rolle.as_bytes(), W_HALTER, aufloesen).map(|_| ()),
            Err(Fehler::Form)
        );
        // the Linux form of the same file is refused, and the Windows form under Linux too
        assert_eq!(lesen(w_gut().as_bytes()).map(|_| ()), Err(Fehler::Form));
        assert_eq!(
            lesen_als(GUT.as_bytes(), Plattform::Windows).map(|_| ()),
            Err(Fehler::Form)
        );
    }

    /// A local server is allowed under Windows and kept with its flag; under Linux it stays the error of its own.
    #[test]
    fn lokaler_server_unter_windows() {
        let s = r#""server":{"x":{"host":"127.0.0.1","port":9,"tls":false,"pfad":"/mcp","kopf":"authorization","vorsatz":"Bearer ","schluessel":"mcp.x","freigabe":true,"werkzeuge":{},"lokal":true}}"#;
        let t = w_gut().replacen(r#""server":{}"#, s, 1);
        let k = lesen_als(t.as_bytes(), Plattform::Windows).expect("valid");
        assert!(k.server["x"].lokal);
        let ohne = t.replacen(r#""lokal":true"#, r#""lokal":false"#, 1);
        assert!(
            !lesen_als(ohne.as_bytes(), Plattform::Windows)
                .expect("valid")
                .server["x"]
                .lokal
        );
        let linux = GUT.replacen(r#""server":{}"#, s, 1);
        assert_eq!(lesen(linux.as_bytes()).map(|_| ()), Err(Fehler::Lokal));
    }

    /// The SIDs of persons: both prefixes, the borders of a number, and each counter probe.
    #[test]
    fn sid_einer_person() {
        for gut in [
            "S-1-5-21-1000-1000-1000-1001",
            "S-1-12-1-1-2-3-4",
            "S-1-5-21-0-0-0-0",
            "S-1-5-21-4294967295-1-1-1",
        ] {
            assert!(personen_sid(gut), "{gut}");
        }
        for schlecht in [
            "S-1-5-32-544",
            "S-1-5-21-1-2-3",
            "S-1-5-21-1-2-3-4-5",
            "S-1-5-21-01-2-3-4",
            "S-1-5-21-4294967296-1-1-1",
            "S-1-5-21-1-2-3-",
            "S-1-5-21--2-3-4",
            "S-1-5-21-1-2-3-+4",
            "S-1-12-2-1-2-3-4",
            "S-1-5-80-1-2-3-4",
            "s-1-5-21-1-2-3-4",
            "1000",
            "",
        ] {
            assert!(!personen_sid(schlecht), "{schlecht}");
        }
    }

    /// The names of services: the prefix, the length 1 to 32 and the characters.
    #[test]
    fn name_eines_dienstes() {
        assert!(dienstname(r"NT SERVICE\wb-hub"));
        assert!(dienstname(&format!(r"NT SERVICE\wb-{}", "a".repeat(32))));
        assert!(dienstname(r"NT SERVICE\wb-0-9"));
        for schlecht in [
            r"NT SERVICE\wb-".to_owned(),
            format!(r"NT SERVICE\wb-{}", "a".repeat(33)),
            r"NT SERVICE\wb-Hub".to_owned(),
            r"NT SERVICE\wb_hub".to_owned(),
            r"NT SERVICE\hub".to_owned(),
            r"nt service\wb-hub".to_owned(),
            r"NT SERVICE\wb-hub ".to_owned(),
            "wb-hub".to_owned(),
        ] {
            assert!(!dienstname(&schlecht), "{schlecht}");
        }
    }

    /// Each rule of the form under Windows refuses: no account, too many accounts, a uid as key, the role `oberflaeche`, a group as
    /// name.
    #[test]
    fn windows_form_gegenproben() {
        let konten = |n: usize| {
            (0..n)
                .map(|i| {
                    format!(
                        r#""S-1-5-21-1000-1000-1000-{}":{{"person":null}}"#,
                        2000 + i
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let gut62 = w_text(&konten(62), "");
        assert!(lesen_als(gut62.as_bytes(), Plattform::Windows).is_ok());
        // no account with a role (the start form only has all five objects empty), and 63 accounts
        for (n, rolle) in [(0, r#""hub":"NT SERVICE\\wb-hub""#), (63, "")] {
            let t = w_text(&konten(n), rolle);
            assert_eq!(
                lesen_als(t.as_bytes(), Plattform::Windows).map(|_| ()),
                Err(Fehler::Form),
                "{n} accounts"
            );
        }
        let eine = konten(1);
        for (konto, rolle) in [
            (r#""1000":{"person":null}"#, ""),
            (eine.as_str(), r#""oberflaeche":"NT SERVICE\\wb-hub""#),
            (eine.as_str(), r#""bruecke":"wb-bruecke""#),
            (eine.as_str(), r#""fremd":"NT SERVICE\\wb-hub""#),
            (eine.as_str(), r#""hub":1"#),
        ] {
            let t = w_text(konto, rolle);
            assert_eq!(
                lesen_als(t.as_bytes(), Plattform::Windows).map(|_| ()),
                Err(Fehler::Form),
                "{t}"
            );
        }
    }

    /// Rules 1 to 5 of the names at the start, each with its counter probe.
    #[test]
    fn dienstnamen_regeln() {
        let mit = |rollen: &str| {
            let t = w_text(&format!(r#""{W_PERSON}":{{"person":null}}"#), rollen);
            fuer_start_windows(t.as_bytes(), W_HALTER, aufloesen).map(|_| ())
        };
        assert_eq!(mit(r#""bruecke":"NT SERVICE\\wb-modellweg""#), Ok(()));
        for rollen in [
            r#""bruecke":"NT SERVICE\\wb-fehlt""#,
            r#""hub":"NT SERVICE\\wb-lokal""#,
            r#""hub":"NT SERVICE\\wb-modellweg","bruecke":"NT SERVICE\\wb-modellweg""#,
            r#""bruecke":"NT SERVICE\\wb-halter""#,
            r#""hub":"NT SERVICE\\wb-person""#,
        ] {
            assert_eq!(mit(rollen), Err(Fehler::Form), "{rollen}");
        }
        // rule 5 counts a SID of konten only: the same name is fine when the person is not in konten
        let ohne_person = w_text(
            r#""S-1-5-21-1000-1000-1000-1002":{"person":null}"#,
            r#""hub":"NT SERVICE\\wb-person""#,
        );
        let schlecht_praefix = fuer_start_windows(ohne_person.as_bytes(), W_HALTER, aufloesen);
        assert_eq!(
            schlecht_praefix.map(|_| ()),
            Err(Fehler::Form),
            "S-1-5-21- is no service SID"
        );
        let k = lesen_als(ohne_person.as_bytes(), Plattform::Windows).expect("form");
        let r =
            dienstrollen(&k, W_HALTER, |_| Some("S-1-5-80-1-2-3-4-5".to_owned())).expect("valid");
        assert_eq!(r.len(), 1);
        // rule 5 alone: the form of konten never holds a service SID, so the rule is tested on a value made by hand
        let mut k5 = k.clone();
        k5.konten.insert("S-1-5-80-1-2-3-4-5".to_owned(), None);
        assert_eq!(
            dienstrollen(&k5, W_HALTER, |_| Some("S-1-5-80-1-2-3-4-5".to_owned())),
            Err(Fehler::Form)
        );
        assert_eq!(
            dienstrollen(&k, "S-1-5-80-1-2-3-4-5", |_| Some(
                "S-1-5-80-1-2-3-4-5".to_owned()
            )),
            Err(Fehler::Form)
        );
    }

    const GIT: &str = r#","git":{"ziele":{"firma":{"host":"git.example.invalid","port":443,"tls":true,"benutzer":"oauth2","schluessel":"anmeldung.git-firma","platzhalter":"wbgit_0123456789abcdef0123456789abcdef","projekte":{"gruppe/repo":"4711"},"geschuetzt":["master","develop"],"ticket_im_zweig":false}}}}"#;

    #[test]
    fn block_git_ist_optional_und_geschlossen() {
        let ohne = lesen(GUT.as_bytes()).expect("without git");
        assert!(ohne.git.ziele.is_empty());
        let mit_text = format!("{}{GIT}", GUT.strip_suffix('}').expect("object"));
        let mit = lesen(mit_text.as_bytes()).expect("with git");
        assert_eq!(
            mit.git.nach_host("git.example.invalid").map(|(n, _)| n),
            Some("firma")
        );
        for (alt, neu) in [
            ("\"tls\":true", "\"tls\":false"),
            ("\"4711\"", "\"47 11\""),
            ("\"ticket_im_zweig\":false", "\"ticket_im_zweig\":0"),
            ("anmeldung.git-firma", "git.firma"),
            ("\"geschuetzt\"", "\"x\":1,\"geschuetzt\""),
            ("{\"ziele\":{\"firma\"", "{\"ziele\":{},\"x\":{\"firma\""),
        ] {
            let schlecht = mit_text.replacen(alt, neu, 1);
            assert_ne!(schlecht, mit_text, "{alt}");
            assert_eq!(lesen(schlecht.as_bytes()), Err(Fehler::Form), "{neu}");
        }
    }
}

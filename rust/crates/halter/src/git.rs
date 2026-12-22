//! The provider adapter git (contract `rust/spec/git-adapter/README.md`): git over HTTPS against a self-hosted Git server of
//! the company. The session holds only a placeholder; the holder checks each request of the git protocol (stages G1 to G7),
//! swaps the placeholder in `authorization` for the token of the target and sends the request to the target, with TLS that
//! trusts only the CA of the company when one is configured. The answer goes back through the leak lock (G9).
//!
//! The library holds the configuration ([`Konfig`]), the reader of a request ([`anfrage_lesen`]), the stages
//! ([`pruefen`]) and the call ([`bearbeiten`]). [`bedienen`] is a front on `127.0.0.1` that plays the model path in the outside
//! test; the op between the model path and the holder is not built yet (contract, OPEN 1).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{Map, Value};

use crate::geheim::Geheim;
use crate::konfig::Adresse;
use crate::{b64, form, gitflow, json, leck, ziel};

/// Largest head of a request of the session in bytes.
pub const KOPF_MAX: usize = 64 * 1024;
/// Largest body of a request of the session in bytes.
pub const KOERPER_MAX: usize = 256 * 1024 * 1024;
/// Most targets.
pub const ZIELE_MAX: usize = 16;
/// Most projects of a target.
pub const PROJEKTE_MAX: usize = 256;
/// Most protected branches of a target.
pub const GESCHUETZT_MAX: usize = 64;
/// Deadline of each read and write on the connection of the session.
pub const FRIST_SITZUNG: Duration = Duration::from_secs(300);

/// The id of an object that is all zeros: a ref that does not exist (create) or is deleted (delete).
fn null_kennung(h: &str) -> bool {
    h.bytes().all(|c| c == b'0')
}

/// One code of a refused or failed request (contract, section 5). The order of the variants is the order of the stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Code {
    /// The block `git` has a wrong form; the holder does not start.
    Konfig,
    /// G1.
    AnfrageForm,
    /// G2.
    ZielUnbekannt,
    /// G3, no `authorization`: 401 with a challenge, so git sends the placeholder of its URL.
    Anmeldung,
    /// G3.
    PlatzhalterUnbekannt,
    /// G4.
    PfadVerboten,
    /// G5, a protected branch, a delete or a ref outside `refs/heads/`.
    ZweigGesperrt,
    /// G5, a branch outside the model.
    ZweigForm,
    /// G6.
    KeinSchluessel,
    /// G7.
    PushOhneFreigabe,
    /// G8.
    ZielFehler,
    /// G8, a compressed answer.
    ZielKomprimiert,
    /// G9.
    LeckGesperrt,
}

impl Code {
    /// The fixed text of the code.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Code::Konfig => "git.konfig",
            Code::AnfrageForm => "git.anfrage_form",
            Code::ZielUnbekannt => "git.ziel_unbekannt",
            Code::Anmeldung => "git.anmeldung",
            Code::PlatzhalterUnbekannt => "git.platzhalter_unbekannt",
            Code::PfadVerboten => "git.pfad_verboten",
            Code::ZweigGesperrt => "git.zweig_gesperrt",
            Code::ZweigForm => "git.zweig_form",
            Code::KeinSchluessel => "git.kein_schluessel",
            Code::PushOhneFreigabe => "git.push_ohne_freigabe",
            Code::ZielFehler => "git.ziel_fehler",
            Code::ZielKomprimiert => "git.ziel_komprimiert",
            Code::LeckGesperrt => "git.leck_gesperrt",
        }
    }

    /// The HTTP status of the answer to the session.
    #[must_use]
    pub fn status(self) -> u16 {
        match self {
            Code::Konfig | Code::AnfrageForm => 400,
            Code::Anmeldung => 401,
            Code::ZielFehler | Code::ZielKomprimiert | Code::LeckGesperrt => 502,
            _ => 403,
        }
    }
}

/// One target: a Git server of the company.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ziel {
    /// Host name the session addresses and the holder connects to.
    pub host: String,
    /// TCP port.
    pub port: u16,
    /// TLS; `false` only for a loopback host.
    pub tls: bool,
    /// Name before the token in `authorization: Basic`.
    pub benutzer: String,
    /// Name of the secret, `anmeldung.<kennung>` (area `person`, the token of the person for this target).
    pub schluessel: String,
    /// The placeholder of this target, `wbgit_<32 hex>`.
    pub platzhalter: String,
    /// Allowed projects: path without `.git` to the stable id of the repository at the server (`repo_id`).
    pub projekte: BTreeMap<String, String>,
    /// Protected branches, without `refs/heads/`.
    pub geschuetzt: Vec<String>,
    /// The project demands a ticket key in the name of a `feature/` branch (contract, section 7).
    pub ticket_im_zweig: bool,
}

/// The block `git` (contract, section 4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Konfig {
    /// Targets by name.
    pub ziele: BTreeMap<String, Ziel>,
}

fn loopback(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "::1" | "localhost")
}

fn feld<'a>(o: &'a Map<String, Value>, k: &str) -> Result<&'a Value, Code> {
    o.get(k).ok_or(Code::Konfig)
}

fn text<'a>(o: &'a Map<String, Value>, k: &str) -> Result<&'a str, Code> {
    feld(o, k)?.as_str().ok_or(Code::Konfig)
}

fn pruefe(ok: bool) -> Result<(), Code> {
    if ok { Ok(()) } else { Err(Code::Konfig) }
}

/// `true` for a project path: 1 to 8 segments of `[A-Za-z0-9._-]`, no segment `.` or `..`, not ending on `.git`.
#[must_use]
pub fn projekt_form(p: &str) -> bool {
    let teile: Vec<&str> = p.split('/').collect();
    (1..=8).contains(&teile.len())
        && p.len() <= 512
        && p.strip_suffix(".git").is_none()
        && teile.iter().all(|s| {
            !s.is_empty()
                && *s != "."
                && *s != ".."
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        })
}

fn zweigname_form(z: &str) -> bool {
    (1..=255).contains(&z.len())
        && !z.starts_with('/')
        && !z.ends_with('/')
        && !z.starts_with("refs/")
        && !z.contains("//")
        && !z.contains("..")
        && z.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'/' | b'-'))
}

fn liste(
    o: &Map<String, Value>,
    k: &str,
    max: usize,
    form: fn(&str) -> bool,
) -> Result<Vec<String>, Code> {
    let werte = feld(o, k)?.as_array().ok_or(Code::Konfig)?;
    let mut aus: Vec<String> = Vec::new();
    for w in werte {
        let w = w.as_str().ok_or(Code::Konfig)?;
        pruefe(form(w) && !aus.iter().any(|x| x == w))?;
        aus.push(w.to_owned());
    }
    pruefe(aus.len() <= max)?;
    Ok(aus)
}

/// `true` for the stable id of a repository at the server: the GitLab project id, 1 to 20 digits, as the gate at the
/// server reads it.
#[must_use]
pub fn repo_id_form(r: &str) -> bool {
    (1..=20).contains(&r.len()) && r.bytes().all(|c| c.is_ascii_digit())
}

/// The object `projekte`: 1 to [`PROJEKTE_MAX`] paths of [`projekt_form`], each to a `repo_id` of [`repo_id_form`].
fn projekte_lesen(o: &Map<String, Value>) -> Result<BTreeMap<String, String>, Code> {
    let p = feld(o, "projekte")?.as_object().ok_or(Code::Konfig)?;
    pruefe((1..=PROJEKTE_MAX).contains(&p.len()))?;
    let mut aus = BTreeMap::new();
    for (pfad, id) in p {
        let id = id.as_str().ok_or(Code::Konfig)?;
        pruefe(projekt_form(pfad) && repo_id_form(id))?;
        aus.insert(pfad.clone(), id.to_owned());
    }
    Ok(aus)
}

fn platzhalter_form(p: &str) -> bool {
    p.strip_prefix("wbgit_").is_some_and(|h| {
        h.len() == 32
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

fn ziel_lesen(v: &Value) -> Result<Ziel, Code> {
    const FELDER: [&str; 9] = [
        "host",
        "port",
        "tls",
        "benutzer",
        "schluessel",
        "platzhalter",
        "projekte",
        "geschuetzt",
        "ticket_im_zweig",
    ];
    let o = v.as_object().ok_or(Code::Konfig)?;
    pruefe(o.len() == FELDER.len() && FELDER.iter().all(|f| o.contains_key(*f)))?;
    let host = text(o, "host")?;
    pruefe(
        (1..=253).contains(&host.len())
            && host.bytes().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'-' | b':')
            }),
    )?;
    let port = u16::try_from(feld(o, "port")?.as_u64().ok_or(Code::Konfig)?)
        .ok()
        .filter(|p| *p > 0)
        .ok_or(Code::Konfig)?;
    let tls = feld(o, "tls")?.as_bool().ok_or(Code::Konfig)?;
    pruefe(tls || loopback(host))?;
    let benutzer = text(o, "benutzer")?;
    pruefe(
        (1..=64).contains(&benutzer.len())
            && benutzer
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')),
    )?;
    let schluessel = text(o, "schluessel")?;
    pruefe(
        schluessel.len() <= 64
            && schluessel
                .strip_prefix("anmeldung.")
                .is_some_and(form::ist_kennung),
    )?;
    let platzhalter = text(o, "platzhalter")?;
    pruefe(platzhalter_form(platzhalter))?;
    let projekte = projekte_lesen(o)?;
    let geschuetzt = liste(o, "geschuetzt", GESCHUETZT_MAX, zweigname_form)?;
    let ticket_im_zweig = feld(o, "ticket_im_zweig")?.as_bool().ok_or(Code::Konfig)?;
    Ok(Ziel {
        host: host.to_owned(),
        port,
        tls,
        benutzer: benutzer.to_owned(),
        schluessel: schluessel.to_owned(),
        platzhalter: platzhalter.to_owned(),
        projekte,
        geschuetzt,
        ticket_im_zweig,
    })
}

impl Konfig {
    /// Reads the block `git`: strict JSON, closed form (contract, section 4).
    ///
    /// # Errors
    /// [`Code::Konfig`] for every violation.
    pub fn lesen(bytes: &[u8]) -> Result<Konfig, Code> {
        let v = json::streng_lesen(bytes).ok_or(Code::Konfig)?;
        Konfig::aus_wert(&v)
    }

    /// Reads the block `git` from its JSON value, the key `git` of `halter.json` (contract, section 4).
    ///
    /// # Errors
    /// [`Code::Konfig`] for every violation.
    pub fn aus_wert(v: &Value) -> Result<Konfig, Code> {
        let o = v.as_object().ok_or(Code::Konfig)?;
        pruefe(o.len() == 1)?;
        let ziele = feld(o, "ziele")?.as_object().ok_or(Code::Konfig)?;
        pruefe((1..=ZIELE_MAX).contains(&ziele.len()))?;
        let mut aus = BTreeMap::new();
        let mut hosts = BTreeSet::new();
        let mut platzhalter = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (name, z) in ziele {
            pruefe(form::ist_kennung(name))?;
            let z = ziel_lesen(z)?;
            pruefe(hosts.insert(z.host.clone()) && platzhalter.insert(z.platzhalter.clone()))?;
            // a `repo_id` names one repository across all targets: an approval binds it (section 5a)
            for id in z.projekte.values() {
                pruefe(ids.insert(id.clone()))?;
            }
            aus.insert(name.clone(), z);
        }
        Ok(Konfig { ziele: aus })
    }

    /// The target whose `host` is `host`.
    #[must_use]
    pub fn nach_host(&self, host: &str) -> Option<(&str, &Ziel)> {
        self.ziele
            .iter()
            .find(|(_, z)| z.host == host)
            .map(|(n, z)| (n.as_str(), z))
    }
}

/// One request of the session, as the model path (or the front) read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anfrage {
    /// Method.
    pub methode: String,
    /// Path with query.
    pub pfad: String,
    /// The host the session addressed, lower case, without port.
    pub host: String,
    /// Heads, names in lower case, in their order.
    pub kopf: Vec<(String, String)>,
    /// The body, assembled from chunks if it came chunked.
    pub koerper: Vec<u8>,
}

impl Anfrage {
    /// The first value of head `name` (lower case).
    #[must_use]
    pub fn wert(&self, name: &str) -> Option<&str> {
        self.kopf
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, w)| w.as_str())
    }

    fn zahl(&self, name: &str) -> usize {
        self.kopf.iter().filter(|(n, _)| n == name).count()
    }
}

/// The service of a request (stage G4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dienst {
    /// `info/refs` of either service: reads, changes nothing.
    Werbung,
    /// `POST …/git-upload-pack`: fetch and clone.
    Holen,
    /// `POST …/git-receive-pack`: push.
    Schieben,
}

/// One update of a push: old id, new id and the full ref name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aktualisierung {
    /// The old id.
    pub alt: String,
    /// The new id.
    pub neu: String,
    /// The full ref name.
    pub r#ref: String,
}

/// A request that passed stages G1 to G5.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geprueft<'k> {
    /// Name of the target.
    pub name: &'k str,
    /// The target.
    pub ziel: &'k Ziel,
    /// The project, without `.git`.
    pub projekt: String,
    /// The stable id of the repository (`repo_id` of the configuration).
    pub repo_id: &'k str,
    /// The service.
    pub dienst: Dienst,
    /// The updates of a push, empty otherwise.
    pub aktualisierungen: Vec<Aktualisierung>,
    /// The approvals the push options name ([`verweise`]); `None` for an option of another form.
    pub verweise: Option<Vec<(Art, String)>>,
}

fn hexkennung(h: &str) -> bool {
    (h.len() == 40 || h.len() == 64)
        && h.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// The commands at the start of the body of `git-receive-pack` (pkt-line up to the first `0000`); `shallow` lines are skipped.
///
/// # Errors
/// [`Code::AnfrageForm`] for a broken pkt-line, a `push-cert`, a malformed command or no command at all.
pub fn befehle(koerper: &[u8]) -> Result<Vec<Aktualisierung>, Code> {
    let mut aus = Vec::new();
    let mut pos = 0;
    loop {
        let kopf = koerper.get(pos..pos + 4).ok_or(Code::AnfrageForm)?;
        let kopf = std::str::from_utf8(kopf).map_err(|_| Code::AnfrageForm)?;
        let n = usize::from_str_radix(kopf, 16).map_err(|_| Code::AnfrageForm)?;
        if !kopf.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(Code::AnfrageForm);
        }
        if n == 0 {
            break;
        }
        if n <= 4 {
            return Err(Code::AnfrageForm);
        }
        let zeile = koerper.get(pos + 4..pos + n).ok_or(Code::AnfrageForm)?;
        pos += n;
        let zeile = zeile.strip_suffix(b"\n").unwrap_or(zeile);
        let befehl = zeile.split(|c| *c == 0).next().unwrap_or_default();
        let befehl = std::str::from_utf8(befehl).map_err(|_| Code::AnfrageForm)?;
        if befehl.starts_with("shallow ") {
            continue;
        }
        let teile: Vec<&str> = befehl.split(' ').collect();
        let [alt, neu, r] = teile.as_slice() else {
            return Err(Code::AnfrageForm);
        };
        if !hexkennung(alt) || !hexkennung(neu) || alt.len() != neu.len() || r.is_empty() {
            return Err(Code::AnfrageForm);
        }
        aus.push(Aktualisierung {
            alt: (*alt).to_owned(),
            neu: (*neu).to_owned(),
            r#ref: (*r).to_owned(),
        });
    }
    if aus.is_empty() {
        return Err(Code::AnfrageForm);
    }
    Ok(aus)
}

/// The placeholder in `authorization`: the password of `Basic` or the token of `Bearer`.
fn platzhalter_aus(wert: &str) -> Option<String> {
    let (art, rest) = wert.split_once(' ')?;
    let rest = rest.trim();
    if art.eq_ignore_ascii_case("basic") {
        let roh = b64::dekodieren(rest)?;
        let text = String::from_utf8(roh).ok()?;
        text.split_once(':').map(|(_, p)| p.to_owned())
    } else if art.eq_ignore_ascii_case("bearer") {
        Some(rest.to_owned())
    } else {
        None
    }
}

fn dienst_aus(a: &Anfrage) -> Result<(String, Dienst), Code> {
    let (pfad, abfrage) = match a.pfad.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (a.pfad.as_str(), None),
    };
    if !pfad.starts_with('/') || pfad.contains('%') || pfad.contains("//") {
        return Err(Code::PfadVerboten);
    }
    let art = a.wert("content-type");
    let (vorn, dienst) = match (a.methode.as_str(), abfrage) {
        ("GET", Some("service=git-upload-pack" | "service=git-receive-pack")) => {
            (pfad.strip_suffix("/info/refs"), Dienst::Werbung)
        }
        ("POST", None) if art == Some("application/x-git-upload-pack-request") => {
            (pfad.strip_suffix("/git-upload-pack"), Dienst::Holen)
        }
        ("POST", None) if art == Some("application/x-git-receive-pack-request") => {
            (pfad.strip_suffix("/git-receive-pack"), Dienst::Schieben)
        }
        _ => (None, Dienst::Werbung),
    };
    let vorn = vorn.ok_or(Code::PfadVerboten)?;
    let vorn = vorn.strip_prefix('/').unwrap_or(vorn);
    let projekt = vorn.strip_suffix(".git").unwrap_or(vorn);
    if !projekt_form(projekt) {
        return Err(Code::PfadVerboten);
    }
    Ok((projekt.to_owned(), dienst))
}

fn zweige_pruefen(z: &Ziel, aktualisierungen: &[Aktualisierung]) -> Result<(), Code> {
    for u in aktualisierungen {
        let zweig = u
            .r#ref
            .strip_prefix("refs/heads/")
            .ok_or(Code::ZweigGesperrt)?;
        if null_kennung(&u.neu) || z.geschuetzt.iter().any(|g| g == zweig) {
            return Err(Code::ZweigGesperrt);
        }
        if !gitflow::zweig(zweig, z.ticket_im_zweig) {
            return Err(Code::ZweigForm);
        }
    }
    Ok(())
}

/// Stages G1 to G5 (contract, section 5): nothing reaches the target before, and no secret is read.
///
/// # Errors
/// The code of the first stage that fails.
pub fn pruefen<'k>(k: &'k Konfig, a: &Anfrage) -> Result<Geprueft<'k>, Code> {
    let schieben = a.methode == "POST"
        && a.pfad
            .split('?')
            .next()
            .is_some_and(|p| p.ends_with("/git-receive-pack"));
    let kodiert = a
        .wert("content-encoding")
        .is_some_and(|w| !w.eq_ignore_ascii_case("identity"));
    if schieben && kodiert {
        return Err(Code::AnfrageForm);
    }
    let (name, ziel) = k.nach_host(&a.host).ok_or(Code::ZielUnbekannt)?;
    let Some(auth) = a.wert("authorization") else {
        return Err(Code::Anmeldung);
    };
    if a.zahl("authorization") != 1
        || platzhalter_aus(auth).as_deref() != Some(ziel.platzhalter.as_str())
    {
        return Err(Code::PlatzhalterUnbekannt);
    }
    let (projekt, dienst) = dienst_aus(a)?;
    let repo_id = ziel.projekte.get(&projekt).ok_or(Code::PfadVerboten)?;
    let (aktualisierungen, verweise) = if dienst == Dienst::Schieben {
        let u = befehle(&a.koerper)?;
        let optionen = push_optionen(&a.koerper)?;
        zweige_pruefen(ziel, &u)?;
        (u, verweise(&optionen))
    } else {
        (Vec::new(), Some(Vec::new()))
    };
    Ok(Geprueft {
        name,
        ziel,
        projekt,
        repo_id,
        dienst,
        aktualisierungen,
        verweise,
    })
}

/// The kind of an approval (contract, section 5a): the push of a ref, or the Jira smart commands of its new commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// `push`, named by the push option `wb-freigabe=<kennung>`.
    Push,
    /// `jira`, named by the push option `wb-jira-freigabe=<kennung>`.
    Jira,
}

impl Art {
    /// The text of the field `art`.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Art::Push => "push",
            Art::Jira => "jira",
        }
    }

    /// The kind of the text of the field `art`.
    #[must_use]
    pub fn aus_text(t: &str) -> Option<Art> {
        match t {
            "push" => Some(Art::Push),
            "jira" => Some(Art::Jira),
            _ => None,
        }
    }
}

/// `true` for the id of an approval: `fg-` and 1 to 60 bytes of `[a-z0-9-]`, also the name of its file at the gate of the
/// server.
#[must_use]
pub fn kennung_form(k: &str) -> bool {
    k.strip_prefix("fg-").is_some_and(|r| {
        (1..=60).contains(&r.len())
            && r.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    })
}

/// The push option that names a push approval.
pub const OPTION_PUSH: &str = "wb-freigabe=";
/// The push option that names an approval for Jira smart commands.
pub const OPTION_JIRA: &str = "wb-jira-freigabe=";

/// The push options of a body of `git-receive-pack`: the pkt-lines after the first flush up to the next, only when the first
/// command announces `push-options`; otherwise none.
///
/// # Errors
/// [`Code::AnfrageForm`] for a broken pkt-line.
pub fn push_optionen(koerper: &[u8]) -> Result<Vec<String>, Code> {
    let mut pos = 0;
    let mut erste = true;
    let mut angekuendigt = false;
    let mut aus = Vec::new();
    let mut im_teil_der_optionen = false;
    loop {
        let kopf = koerper.get(pos..pos + 4).ok_or(Code::AnfrageForm)?;
        if !kopf.iter().all(u8::is_ascii_hexdigit) {
            return Err(Code::AnfrageForm);
        }
        let n = usize::from_str_radix(
            std::str::from_utf8(kopf).map_err(|_| Code::AnfrageForm)?,
            16,
        )
        .map_err(|_| Code::AnfrageForm)?;
        pos += 4;
        if n == 0 {
            if im_teil_der_optionen || !angekuendigt {
                return Ok(aus);
            }
            im_teil_der_optionen = true;
            continue;
        }
        if n <= 4 {
            return Err(Code::AnfrageForm);
        }
        let zeile = koerper.get(pos..pos + n - 4).ok_or(Code::AnfrageForm)?;
        pos += n - 4;
        let zeile = zeile.strip_suffix(b"\n").unwrap_or(zeile);
        if im_teil_der_optionen {
            aus.push(String::from_utf8(zeile.to_vec()).map_err(|_| Code::AnfrageForm)?);
        } else if erste && !zeile.starts_with(b"shallow ") {
            erste = false;
            angekuendigt = zeile
                .split(|c| *c == 0)
                .nth(1)
                .is_some_and(|caps| caps.split(|c| *c == b' ').any(|c| c == b"push-options"));
        }
    }
}

/// The approvals a push names in its options: (kind, id). `None` for an id of another form or an id named twice.
#[must_use]
pub fn verweise(optionen: &[String]) -> Option<Vec<(Art, String)>> {
    let mut aus: Vec<(Art, String)> = Vec::new();
    for o in optionen {
        let (art, k) = if let Some(k) = o.strip_prefix(OPTION_PUSH) {
            (Art::Push, k)
        } else if let Some(k) = o.strip_prefix(OPTION_JIRA) {
            (Art::Jira, k)
        } else {
            continue;
        };
        if !kennung_form(k) || aus.iter().any(|(_, x)| x == k) {
            return None;
        }
        aus.push((art, k.to_owned()));
    }
    Some(aus)
}

/// One approval bound to one change of one ref (contract, section 5a; the names of the gate of the server).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bindung {
    /// `fg-…`, the id and the name of its file at the gate.
    pub kennung: String,
    /// The kind.
    pub art: Art,
    /// The stable id of the repository.
    pub repo_id: String,
    /// The full ref name.
    pub r#ref: String,
    /// The old id, the null id for a new ref.
    pub alt: String,
    /// The new id.
    pub neu: String,
}

/// The approvals a push uses: the indexes in `bindungen`, or `None` if the push may not go. Each update needs a push approval
/// named in `verweise`; each named id needs an approval of its kind for exactly one update of this push in `repo_id`; one kind
/// per update at most once.
#[must_use]
pub fn zuordnen(
    bindungen: &[Bindung],
    repo_id: &str,
    aktualisierungen: &[Aktualisierung],
    verweise: &[(Art, String)],
) -> Option<Vec<usize>> {
    let mut genutzt: Vec<(usize, usize)> = Vec::new();
    for (art, kennung) in verweise {
        let i = bindungen
            .iter()
            .position(|b| b.kennung == *kennung && b.art == *art && b.repo_id == repo_id)?;
        let b = &bindungen[i];
        let u = aktualisierungen
            .iter()
            .position(|u| u.r#ref == b.r#ref && u.alt == b.alt && u.neu == b.neu)?;
        if genutzt
            .iter()
            .any(|(j, v)| *v == u && bindungen[*j].art == *art)
        {
            return None;
        }
        genutzt.push((i, u));
    }
    let alle = (0..aktualisierungen.len()).all(|u| {
        genutzt
            .iter()
            .any(|(j, v)| *v == u && bindungen[*j].art == Art::Push)
    });
    alle.then(|| genutzt.into_iter().map(|(i, _)| i).collect())
}

/// The approvals of pushes (contract, section 5a; issued by the decision point, OPEN 2).
pub trait Freigaben {
    /// Redeems the approvals of one push to the repository `repo_id` that its options name ([`zuordnen`]): `true` only if
    /// the push may go and none of them was used, and then all of them are used; otherwise none is used.
    fn einloesen(
        &self,
        repo_id: &str,
        aktualisierungen: &[Aktualisierung],
        verweise: &[(Art, String)],
    ) -> bool;
}

/// Longest time from `ausgestellt` to `gueltig_bis` of an approval: 24 h.
pub const FREIGABE_SPANNE_MS: i64 = 86_400_000;

/// Redeems the given pairs (`kennung`, end in ms) under one lock, all or none; `false` if one was used.
pub type Einloeser<'a> = dyn Fn(&[(String, i64)]) -> bool + 'a;

/// Signed approvals of one request of `git.aufruf` (contract, section 5a): each `{daten, signatur}`, Ed25519 of the decision
/// point over the RFC 8785 bytes of `daten`, with a `kid` of `halter.json`; `kennung` once.
pub struct Signiert<'a> {
    /// The approvals of the request.
    pub liste: &'a [Value],
    /// Public keys per `kid`.
    pub kids: &'a BTreeMap<String, [u8; 32]>,
    /// The own clock, ms since 1970.
    pub jetzt_ms: i64,
    /// End of the start; an approval issued before is refused.
    pub start_ms: i64,
    /// Redeems all given ids with their end under one lock, all or none.
    pub einloesen: &'a Einloeser<'a>,
}

fn feldtext<'a>(o: &'a Map<String, Value>, k: &str) -> &'a str {
    o.get(k).and_then(Value::as_str).unwrap_or("")
}

impl Signiert<'_> {
    /// The binding of a valid approval with its end in ms: known `kid`, valid signature, `art`, `kennung` in form, time
    /// rules (`ausgestellt` not before the start and at most 5 s ahead, `gueltig_bis` not passed and at most 24 h after
    /// `ausgestellt`).
    fn gueltig(&self, f: &Value) -> Option<(Bindung, i64)> {
        let o = f.as_object()?;
        let daten = o.get("daten")?.as_object()?;
        let oeff = self.kids.get(feldtext(daten, "kid"))?;
        let sig: [u8; 64] = b64::dekodieren(feldtext(o, "signatur"))?.try_into().ok()?;
        let bytes = json::kanonisch(&Value::Object(daten.clone()))?;
        if !crate::ed25519::pruefen(oeff, bytes.as_bytes(), &sig) {
            return None;
        }
        let art = Art::aus_text(feldtext(daten, "art"))?;
        let kennung = feldtext(daten, "kennung");
        let ausgestellt = daten.get("ausgestellt")?.as_i64()?;
        let ende = daten.get("gueltig_bis")?.as_i64()?.checked_mul(1000)?;
        let zeit_ok = kennung_form(kennung)
            && (1..=FREIGABE_SPANNE_MS).contains(&(ende - ausgestellt))
            && ausgestellt <= self.jetzt_ms + crate::pruefung::SCHEIN_VORLAUF
            && ausgestellt >= self.start_ms
            && self.jetzt_ms <= ende;
        let b = Bindung {
            kennung: kennung.to_owned(),
            art,
            repo_id: feldtext(daten, "repo_id").to_owned(),
            r#ref: feldtext(daten, "ref").to_owned(),
            alt: feldtext(daten, "alt").to_owned(),
            neu: feldtext(daten, "neu").to_owned(),
        };
        zeit_ok.then_some((b, ende))
    }
}

impl Freigaben for Signiert<'_> {
    fn einloesen(
        &self,
        repo_id: &str,
        aktualisierungen: &[Aktualisierung],
        verweise: &[(Art, String)],
    ) -> bool {
        let gueltig: Vec<(Bindung, i64)> =
            self.liste.iter().filter_map(|f| self.gueltig(f)).collect();
        let bindungen: Vec<Bindung> = gueltig.iter().map(|(b, _)| b.clone()).collect();
        let Some(genutzt) = zuordnen(&bindungen, repo_id, aktualisierungen, verweise) else {
            return false;
        };
        let paare: Vec<(String, i64)> = genutzt
            .iter()
            .map(|i| (gueltig[*i].0.kennung.clone(), gueltig[*i].1))
            .collect();
        (self.einloesen)(&paare)
    }
}

/// What the holder part needs for a call: the configuration, the secrets it holds, the approvals.
pub struct Halterteil<'a> {
    /// The block `git`.
    pub konfig: &'a Konfig,
    /// Secrets of the caller by name (`anmeldung.<kennung>`).
    pub werte: &'a BTreeMap<String, Geheim>,
    /// Every secret the holder holds, for the leak lock; `None` takes the value of the target alone.
    pub sperre: Option<&'a [Geheim]>,
    /// The approvals.
    pub freigaben: &'a dyn Freigaben,
}

/// Where an answer goes: the HTTP connection of the front ([`Http`]) or the lines of the op `git.aufruf` (the server of the
/// holder). The heads are checked: names `^[a-z0-9-]{1,64}$`, values printable ASCII up to 8192 bytes, at most 64.
pub trait Ausgang {
    /// Status and heads.
    ///
    /// # Errors
    /// The session is gone.
    fn kopf(&mut self, status: u16, zeilen: &[(String, String)]) -> io::Result<()>;
    /// One part of the body.
    ///
    /// # Errors
    /// The session is gone.
    fn teil(&mut self, daten: &[u8]) -> io::Result<()>;
    /// The end of a whole answer.
    ///
    /// # Errors
    /// The session is gone.
    fn ende(&mut self) -> io::Result<()>;
    /// The end of an answer whose head went out already, with `code` (G8 or G9): the front breaks off without the last
    /// chunk, the op ends with an error line.
    fn abbruch(&mut self, code: Code);
}

/// The answer as HTTP/1.1 with chunks and `connection: close`.
pub struct Http<'a>(pub &'a mut dyn Write);

impl Ausgang for Http<'_> {
    fn kopf(&mut self, status: u16, zeilen: &[(String, String)]) -> io::Result<()> {
        let mut k = format!("HTTP/1.1 {status} {}\r\n", grund(status));
        for (n, w) in zeilen {
            k.push_str(n);
            k.push_str(": ");
            k.push_str(w);
            k.push_str("\r\n");
        }
        k.push_str("transfer-encoding: chunked\r\nconnection: close\r\n\r\n");
        self.0.write_all(k.as_bytes())
    }

    fn teil(&mut self, daten: &[u8]) -> io::Result<()> {
        stueck(self.0, daten)
    }

    fn ende(&mut self) -> io::Result<()> {
        self.0.write_all(b"0\r\n\r\n")?;
        self.0.flush()
    }

    fn abbruch(&mut self, _code: Code) {}
}

/// The answer of a refusal: status, `content-type: text/plain`, `x-werkbank-code` and the code with LF as body; for
/// [`Code::Anmeldung`] the challenge `www-authenticate: Basic realm="werkbank"`.
///
/// # Errors
/// The session is gone.
pub fn ablehnung(aus: &mut dyn Ausgang, code: Code) -> io::Result<()> {
    let mut zeilen = vec![
        ("content-type".to_owned(), "text/plain".to_owned()),
        ("x-werkbank-code".to_owned(), code.text().to_owned()),
    ];
    if code == Code::Anmeldung {
        zeilen.push((
            "www-authenticate".to_owned(),
            "Basic realm=\"werkbank\"".to_owned(),
        ));
    }
    aus.kopf(code.status(), &zeilen)?;
    aus.teil(format!("{}\n", code.text()).as_bytes())?;
    aus.ende()
}

/// The result of one request for the log of the holder: code (none when sent), status and target. Never a head, a body or
/// a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bericht {
    /// The code of a refusal or failure; `None` when the answer of the target went out whole.
    pub code: Option<Code>,
    /// The status sent to the session.
    pub status: u16,
    /// Name of the target, if known.
    pub ziel: Option<String>,
}

impl Bericht {
    /// The log line: `git <code or git.gesendet> <status> <target or -> <method> <path>`.
    #[must_use]
    pub fn zeile(&self, a: Option<&Anfrage>) -> String {
        let code = self.code.map_or("git.gesendet", Code::text);
        let ziel = self.ziel.as_deref().unwrap_or("-");
        let (m, p) = a.map_or(("-", "-"), |a| (a.methode.as_str(), a.pfad.as_str()));
        format!("git {code} {} {ziel} {m} {p}", self.status)
    }
}

fn grund(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        502 => "Bad Gateway",
        _ => "Status",
    }
}

/// Heads of the session that never go to the target; the holder sets its own.
const KOPF_NICHT_ZUM_ZIEL: [&str; 9] = [
    "authorization",
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "expect",
    "accept-encoding",
    "cookie",
    "keep-alive",
];

/// Heads of the target that never go to the session.
const KOPF_NICHT_ZUR_SITZUNG: [&str; 7] = [
    "connection",
    "content-length",
    "transfer-encoding",
    "set-cookie",
    "www-authenticate",
    "keep-alive",
    "upgrade",
];

fn kopf_zum_ziel(a: &Anfrage) -> Map<String, Value> {
    let mut m = Map::new();
    for (n, w) in &a.kopf {
        if KOPF_NICHT_ZUM_ZIEL.contains(&n.as_str())
            || n.starts_with("proxy-")
            || n == "upgrade"
            || n == "te"
        {
            continue;
        }
        let neu = match m.get(n).and_then(Value::as_str) {
            Some(alt) => format!("{alt}, {w}"),
            None => w.clone(),
        };
        m.insert(n.clone(), Value::String(neu));
    }
    m
}

/// The token in the form of `authorization: Basic`: Base64 of `<benutzer>:<token>`, held as a secret so it is zeroed.
fn basic(benutzer: &str, wert: &Geheim) -> Geheim {
    let mut roh = Vec::with_capacity(benutzer.len() + 1 + wert.bytes().len());
    roh.extend_from_slice(benutzer.as_bytes());
    roh.push(b':');
    roh.extend_from_slice(wert.bytes());
    let k = b64::kodieren(&roh);
    roh.fill(0);
    Geheim::neu(k.into_bytes())
}

fn stueck(aus: &mut dyn Write, daten: &[u8]) -> io::Result<()> {
    if daten.is_empty() {
        return Ok(());
    }
    aus.write_all(format!("{:x}\r\n", daten.len()).as_bytes())?;
    aus.write_all(daten)?;
    aus.write_all(b"\r\n")
}

/// The address of a target with the head of the token.
fn adresse(z: &Ziel) -> Adresse {
    Adresse {
        host: z.host.clone(),
        port: z.port,
        tls: z.tls,
        kopf: "authorization".to_owned(),
        vorsatz: "Basic ".to_owned(),
    }
}

/// An open connection to the target, the head of its answer and the bytes of the body already read.
type Verbunden = (Box<dyn ziel::Leitung>, ziel::Antwortkopf, Vec<u8>);

/// Connects to the target, sends one request with the token and reads the head of the answer.
fn anfragen(
    z: &Ziel,
    wert: &Geheim,
    methode: &str,
    pfad: &str,
    kopf: &Map<String, Value>,
    koerper: Option<&[u8]>,
) -> Result<Verbunden, Code> {
    let adresse = adresse(z);
    let schluessel = basic(&z.benutzer, wert);
    let mut bytes = ziel::anfrage(
        methode,
        pfad,
        &adresse,
        kopf,
        schluessel.bytes(),
        koerper,
        false,
    );
    let mut leitung = ziel::verbinden(&adresse).map_err(|_| Code::ZielFehler)?;
    let gesendet = leitung.write_all(&bytes).and_then(|()| leitung.flush());
    bytes.fill(0);
    gesendet.map_err(|_| Code::ZielFehler)?;
    let (kopf, vorrat) =
        ziel::kopf_lesen(leitung.as_mut(), ziel::FRIST_KOPF).map_err(|_| Code::ZielFehler)?;
    if kopf.komprimiert() {
        return Err(Code::ZielKomprimiert);
    }
    Ok((leitung, kopf, vorrat))
}

/// The heads of the target for the session: without [`KOPF_NICHT_ZUR_SITZUNG`]; names `^[a-z0-9-]{1,64}$`, values printable
/// ASCII up to 8192 bytes, at most 64, else [`Code::ZielFehler`].
fn kopf_zur_sitzung(kopf: &ziel::Antwortkopf) -> Result<Vec<(String, String)>, Code> {
    let zeilen: Vec<(String, String)> = kopf
        .zeilen
        .iter()
        .filter(|(n, _)| !KOPF_NICHT_ZUR_SITZUNG.contains(&n.as_str()))
        .cloned()
        .collect();
    let gut = zeilen.len() <= 64
        && zeilen.iter().all(|(n, w)| {
            (1..=64).contains(&n.len())
                && n.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                && w.len() <= 8192
                && w.bytes().all(|c| (0x20..=0x7e).contains(&c))
        });
    if gut {
        Ok(zeilen)
    } else {
        Err(Code::ZielFehler)
    }
}

/// Sends the checked request with the token to the target and gives the answer to `aus` (G8, G9). `Err` with `true` means
/// the head went out already.
fn senden(
    z: &Ziel,
    wert: &Geheim,
    sperrwerte: &[Geheim],
    a: &Anfrage,
    aus: &mut dyn Ausgang,
) -> Result<u16, (Code, bool)> {
    let koerper = (a.methode == "POST" || !a.koerper.is_empty()).then_some(a.koerper.as_slice());
    let (mut leitung, kopf, vorrat) =
        anfragen(z, wert, &a.methode, &a.pfad, &kopf_zum_ziel(a), koerper)
            .map_err(|c| (c, false))?;
    let zeilen = kopf_zur_sitzung(&kopf).map_err(|c| (c, false))?;
    let mut text = String::new();
    for (n, w) in &zeilen {
        text.push_str(n);
        text.push_str(": ");
        text.push_str(w);
        text.push_str("\r\n");
    }
    if leck::trifft(sperrwerte, text.as_bytes()) {
        return Err((Code::LeckGesperrt, false));
    }
    let mut koerper = ziel::Koerper::neu(leitung.as_mut(), &kopf, vorrat, &a.methode)
        .map_err(|_| (Code::ZielFehler, false))?;
    let mut sperre = leck::Sperre::neu(sperrwerte);
    let mut offen = aus.kopf(kopf.status, &zeilen).is_ok();
    loop {
        let teil = match koerper.naechstes() {
            Ok(Some(t)) => t,
            Ok(None) => break,
            Err(_) => {
                aus.abbruch(Code::ZielFehler);
                return Err((Code::ZielFehler, true));
            }
        };
        let Ok(frei) = sperre.schieben(&teil) else {
            aus.abbruch(Code::LeckGesperrt);
            return Err((Code::LeckGesperrt, true));
        };
        if offen && !frei.is_empty() {
            offen = aus.teil(&frei).is_ok();
        }
    }
    let rest = sperre.ende();
    if offen {
        let _ = (if rest.is_empty() {
            Ok(())
        } else {
            aus.teil(&rest)
        })
        .and_then(|()| aus.ende());
    }
    Ok(kopf.status)
}

/// Largest answer of `info/refs` the holder reads for the check of `release/` (G6a).
const WERBUNG_MAX: usize = 16 * 1024 * 1024;

/// The branches `release/*` of the target (G6a): `GET /<projekt>.git/info/refs?service=git-receive-pack` with the token; the
/// answer goes nowhere but into this check.
fn releases(z: &Ziel, wert: &Geheim, projekt: &str) -> Result<Vec<String>, Code> {
    let pfad = format!("/{projekt}.git/info/refs?service=git-receive-pack");
    let mut kopf = Map::new();
    kopf.insert(
        "user-agent".to_owned(),
        Value::String("git/werkbank-halter".to_owned()),
    );
    let (mut leitung, k, vorrat) = anfragen(z, wert, "GET", &pfad, &kopf, None)?;
    if k.status != 200 {
        return Err(Code::ZielFehler);
    }
    let mut koerper =
        ziel::Koerper::neu(leitung.as_mut(), &k, vorrat, "GET").map_err(|_| Code::ZielFehler)?;
    let mut alles = Vec::new();
    while let Some(t) = koerper.naechstes().map_err(|_| Code::ZielFehler)? {
        alles.extend_from_slice(&t);
        if alles.len() > WERBUNG_MAX {
            return Err(Code::ZielFehler);
        }
    }
    Ok(werbung_refs(&alles)?
        .into_iter()
        .filter_map(|r| r.strip_prefix("refs/heads/").map(str::to_owned))
        .filter(|r| r.starts_with("release/"))
        .collect())
}

/// The ref names of an advertisement of `git-receive-pack` (pkt-line; `# service=` and flushes are skipped).
///
/// # Errors
/// [`Code::ZielFehler`] for a broken pkt-line.
pub fn werbung_refs(b: &[u8]) -> Result<Vec<String>, Code> {
    let mut aus = Vec::new();
    let mut pos = 0;
    while pos < b.len() {
        let kopf = b.get(pos..pos + 4).ok_or(Code::ZielFehler)?;
        if !kopf.iter().all(u8::is_ascii_hexdigit) {
            return Err(Code::ZielFehler);
        }
        let n = usize::from_str_radix(std::str::from_utf8(kopf).map_err(|_| Code::ZielFehler)?, 16)
            .map_err(|_| Code::ZielFehler)?;
        if n == 0 {
            pos += 4;
            continue;
        }
        if n <= 4 {
            return Err(Code::ZielFehler);
        }
        let zeile = b.get(pos + 4..pos + n).ok_or(Code::ZielFehler)?;
        pos += n;
        let zeile = zeile.strip_suffix(b"\n").unwrap_or(zeile);
        let vorn = zeile.split(|c| *c == 0).next().unwrap_or_default();
        let vorn = String::from_utf8_lossy(vorn);
        if vorn.starts_with('#') {
            continue;
        }
        if let Some((_, r)) = vorn.split_once(' ')
            && r != "capabilities^{}"
        {
            aus.push(r.to_owned());
        }
    }
    Ok(aus)
}

/// G6a: a push that makes a branch `release/*` while the target has another, or makes two at once, is
/// [`Code::ZweigGesperrt`]. Only then the holder reads the refs of the target.
fn ein_release(g: &Geprueft<'_>, wert: &Geheim) -> Result<(), Code> {
    let neue: Vec<&str> = g
        .aktualisierungen
        .iter()
        .filter(|u| null_kennung(&u.alt))
        .filter_map(|u| u.r#ref.strip_prefix("refs/heads/"))
        .filter(|z| z.starts_with("release/"))
        .collect();
    if neue.is_empty() {
        return Ok(());
    }
    if neue.len() > 1 {
        return Err(Code::ZweigGesperrt);
    }
    let da = releases(g.ziel, wert, &g.projekt)?;
    if da.iter().any(|r| r != neue[0]) {
        return Err(Code::ZweigGesperrt);
    }
    Ok(())
}

/// One request: stages G1 to G7, then the call (G8, G9). Every refusal before the call gives its answer to `aus`; a hit of
/// the leak lock in the body ends the answer with [`Ausgang::abbruch`].
pub fn bearbeiten(h: &Halterteil<'_>, a: &Anfrage, aus: &mut dyn Ausgang) -> Bericht {
    let ablehnen = |code: Code, ziel: Option<&str>, aus: &mut dyn Ausgang| {
        let _ = ablehnung(aus, code);
        Bericht {
            code: Some(code),
            status: code.status(),
            ziel: ziel.map(str::to_owned),
        }
    };
    let g = match pruefen(h.konfig, a) {
        Ok(g) => g,
        Err(code) => {
            let ziel = h.konfig.nach_host(&a.host).map(|(n, _)| n);
            return ablehnen(code, ziel, aus);
        }
    };
    let Some(wert) = h.werte.get(&g.ziel.schluessel) else {
        return ablehnen(Code::KeinSchluessel, Some(g.name), aus);
    };
    if g.dienst == Dienst::Schieben {
        if let Err(code) = ein_release(&g, wert) {
            return ablehnen(code, Some(g.name), aus);
        }
        let frei = g
            .verweise
            .as_deref()
            .is_some_and(|v| h.freigaben.einloesen(g.repo_id, &g.aktualisierungen, v));
        if !frei {
            return ablehnen(Code::PushOhneFreigabe, Some(g.name), aus);
        }
    }
    let sperrwerte = h.sperre.unwrap_or(std::slice::from_ref(wert));
    match senden(g.ziel, wert, sperrwerte, a, aus) {
        Ok(status) => Bericht {
            code: None,
            status,
            ziel: Some(g.name.to_owned()),
        },
        // the head went out already: no second answer
        Err((code, true)) => Bericht {
            code: Some(code),
            status: code.status(),
            ziel: Some(g.name.to_owned()),
        },
        Err((code, false)) => ablehnen(code, Some(g.name), aus),
    }
}

/// Reads from `s` with `puffer` holding bytes already read.
struct Leser<'s, S> {
    s: &'s mut S,
    puffer: Vec<u8>,
}

impl<S: Read> Leser<'_, S> {
    fn mehr(&mut self) -> Result<(), Code> {
        let mut b = [0u8; 16 * 1024];
        loop {
            match self.s.read(&mut b) {
                Ok(0) => return Err(Code::AnfrageForm),
                Ok(n) => {
                    self.puffer.extend_from_slice(&b[..n]);
                    return Ok(());
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Err(Code::AnfrageForm),
            }
        }
    }

    /// Bytes up to and without `ende`, at most `max`.
    fn bis(&mut self, ende: &[u8], max: usize) -> Result<Vec<u8>, Code> {
        loop {
            if let Some(p) = self.puffer.windows(ende.len()).position(|f| f == ende) {
                let mut zeile: Vec<u8> = self.puffer.drain(..p + ende.len()).collect();
                zeile.truncate(p);
                return Ok(zeile);
            }
            if self.puffer.len() > max {
                return Err(Code::AnfrageForm);
            }
            self.mehr()?;
        }
    }

    fn genau(&mut self, n: usize) -> Result<Vec<u8>, Code> {
        while self.puffer.len() < n {
            self.mehr()?;
        }
        Ok(self.puffer.drain(..n).collect())
    }
}

fn kopfname(n: &str) -> bool {
    !n.is_empty()
        && n.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c))
}

fn stueckweise<S: Read>(l: &mut Leser<'_, S>) -> Result<Vec<u8>, Code> {
    let mut aus = Vec::new();
    loop {
        let zeile = l.bis(b"\r\n", 1024)?;
        let zeile = std::str::from_utf8(&zeile).map_err(|_| Code::AnfrageForm)?;
        let groesse = zeile.split(';').next().unwrap_or_default().trim();
        if groesse.is_empty() || groesse.len() > 8 {
            return Err(Code::AnfrageForm);
        }
        let n = usize::from_str_radix(groesse, 16).map_err(|_| Code::AnfrageForm)?;
        if n == 0 {
            // trailer lines up to the empty line
            while !l.bis(b"\r\n", 8 * 1024)?.is_empty() {}
            return Ok(aus);
        }
        if aus.len() + n > KOERPER_MAX {
            return Err(Code::AnfrageForm);
        }
        aus.extend_from_slice(&l.genau(n)?);
        if l.genau(2)? != b"\r\n" {
            return Err(Code::AnfrageForm);
        }
    }
}

fn host_ohne_port(h: &str) -> Option<String> {
    let h = h.trim();
    let host = if let Some(rest) = h.strip_prefix('[') {
        rest.split_once(']')?.0
    } else {
        h.split(':').next()?
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Method, path and heads of a request.
type Zerlegt = (String, String, Vec<(String, String)>);

fn kopf_zerlegen(kopf: &[u8]) -> Result<Zerlegt, Code> {
    let text = std::str::from_utf8(kopf).map_err(|_| Code::AnfrageForm)?;
    let mut zeilen = text.split("\r\n");
    let erste: Vec<&str> = zeilen.next().unwrap_or_default().split(' ').collect();
    let [methode, pfad, fassung] = erste.as_slice() else {
        return Err(Code::AnfrageForm);
    };
    if !matches!(*fassung, "HTTP/1.1" | "HTTP/1.0") || !kopfname(methode) || !pfad.starts_with('/')
    {
        return Err(Code::AnfrageForm);
    }
    if !pfad.bytes().all(|c| (0x21..=0x7e).contains(&c)) {
        return Err(Code::AnfrageForm);
    }
    let mut k = Vec::new();
    for z in zeilen {
        let (n, w) = z.split_once(':').ok_or(Code::AnfrageForm)?;
        let w = w.trim_matches([' ', '\t']);
        if !kopfname(n) || !w.bytes().all(|c| c == b'\t' || (0x20..=0x7e).contains(&c)) {
            return Err(Code::AnfrageForm);
        }
        k.push((n.to_ascii_lowercase(), w.to_owned()));
    }
    Ok(((*methode).to_owned(), (*pfad).to_owned(), k))
}

/// Reads one HTTP/1.1 request of the session (stage G1). An `expect: 100-continue` gets its `100 Continue` before the body.
///
/// # Errors
/// [`Code::AnfrageForm`] for every violation of the form, a head over [`KOPF_MAX`], a body over [`KOERPER_MAX`] or a
/// connection that ends early.
pub fn anfrage_lesen<S: Read + Write>(s: &mut S) -> Result<Anfrage, Code> {
    let mut l = Leser {
        s,
        puffer: Vec::new(),
    };
    let kopf = l.bis(b"\r\n\r\n", KOPF_MAX)?;
    let (methode, pfad, kopf) = kopf_zerlegen(&kopf)?;
    let mut a = Anfrage {
        methode,
        pfad,
        host: String::new(),
        kopf,
        koerper: Vec::new(),
    };
    if a.zahl("host") != 1 || a.zahl("content-length") > 1 || a.zahl("transfer-encoding") > 1 {
        return Err(Code::AnfrageForm);
    }
    a.host = a
        .wert("host")
        .and_then(host_ohne_port)
        .ok_or(Code::AnfrageForm)?;
    let te = a.wert("transfer-encoding").map(str::to_owned);
    let cl = a.wert("content-length").map(str::to_owned);
    let laenge = match (&te, &cl) {
        (Some(_), Some(_)) => return Err(Code::AnfrageForm),
        (Some(t), None) if !t.eq_ignore_ascii_case("chunked") => return Err(Code::AnfrageForm),
        (None, Some(c)) => Some(c.parse::<usize>().map_err(|_| Code::AnfrageForm)?),
        (Some(_), None) => None,
        (None, None) => Some(0),
    };
    if laenge.is_some_and(|n| n > KOERPER_MAX) {
        return Err(Code::AnfrageForm);
    }
    if a.wert("expect")
        .is_some_and(|w| w.eq_ignore_ascii_case("100-continue"))
        && laenge != Some(0)
    {
        l.s.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
            .and_then(|()| l.s.flush())
            .map_err(|_| Code::AnfrageForm)?;
    }
    a.koerper = match laenge {
        Some(n) => l.genau(n)?,
        None => stueckweise(&mut l)?,
    };
    Ok(a)
}

/// The front on `127.0.0.1`: one request per connection, answered with `connection: close`; `protokoll` gets the line of
/// [`Bericht::zeile`]. In the product the model path takes this place (contract, section 2).
pub fn bedienen(h: &Halterteil<'_>, mut strom: TcpStream, protokoll: &mut dyn FnMut(&str)) {
    let _ = strom.set_read_timeout(Some(FRIST_SITZUNG));
    let _ = strom.set_write_timeout(Some(FRIST_SITZUNG));
    match anfrage_lesen(&mut strom) {
        Ok(a) => {
            let b = bearbeiten(h, &a, &mut Http(&mut strom));
            protokoll(&b.zeile(Some(&a)));
        }
        Err(code) => {
            let _ = ablehnung(&mut Http(&mut strom), code);
            let b = Bericht {
                code: Some(code),
                status: code.status(),
                ziel: None,
            };
            protokoll(&b.zeile(None));
        }
    }
    let _ = strom.flush();
    let _ = strom.shutdown(std::net::Shutdown::Both);
}

#[cfg(test)]
mod tests;

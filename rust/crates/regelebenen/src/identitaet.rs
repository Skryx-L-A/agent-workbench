//! Groups and roles from the identity service of the company (A211; contract, section 15.23).
//!
//! The connector of the company writes the file `identitaet.json` next to the company default; the product never asks the
//! identity service itself. The company default maps groups of that file to admins, to the role `einsicht` and to groups of the
//! level team (field `identitaet`). This module reads the file ([`laden`], [`pruefen`]), reads the mapping
//! ([`Abbildung::aus_vorgabe`]) and applies both to a [`Stand`] ([`anwenden`]). It opens no file and reads no clock: the
//! caller hands in the bytes and the time.
//!
//! A group is the pair of its source (`quelle`, the namespace of one identity source) and its stable identifier there (`kennung`,
//! for example a SID, an objectGUID or the group id of OIDC). A role binds only to that pair, never to the display name: a renamed
//! group keeps its role, a new group with the old name gets none, and the same identifier in two sources are two groups (15.23.3).
//!
//! SECURITY (fail closed): a missing, invalid or expired file gives no rights; the list of admin accounts of the company default
//! counts as before. Team rules are restrictions; they stay with the last valid file (15.23.4, decision of the contract owner,
//! 18.12.2026). No account, no identifier and no group name of the file reaches a line ([`wechsel`], [`Identitaetsfehler::zeile`]).

use serde_json::{Map, Value, json};

use crate::einstellung::Stand;
use crate::{json, katalog, vorgabe};

/// The name of the file, in the folder of the company default.
pub const NAME: &str = "identitaet.json";
/// The field of the mapping in the company default.
pub const FELD: &str = "identitaet";
/// Most bytes of the file (16 MiB); a longer file is `identitaet.ungueltig`.
pub const GRENZE_DATEI: usize = 16 * 1024 * 1024;
/// Most entries of `konten`.
pub const KONTEN_MAX: usize = 65_536;
/// Most groups of one account, and most entries of each list of the mapping.
pub const GRUPPEN_MAX: usize = 256;
/// Most characters of an identifier (`kennung`) and of a display name (`name`).
pub const KENNUNG_MAX: usize = 256;
/// Most characters of a source (`quelle`), of the issuer of a person (`aussteller`) and of the platform id of an account
/// (`konto_id`).
pub const QUELLE_MAX: usize = 1024;
/// Most characters of the name of the connector (`anschluss`).
pub const ANSCHLUSS_MAX: usize = 64;
/// Longest validity of the file: `gueltig_bis` lies at most 15 minutes after `erstellt` (answer of the company to A211, proposal 2:
/// privileged rights at most 15 minutes without renewal).
pub const GUELTIG_MAX_MS: i64 = 15 * 60 * 1000;
/// The only form of the file.
pub const FASSUNG: u64 = 1;
/// The kind of the line of a change of the effective roles (15.23.4, rule 4).
pub const ZEILE_ROLLE: &str = "identitaet.rolle";
/// The kind of the line of a code (15.23.5).
pub const ZEILE_CODE: &str = "identitaet.code";

/// The codes of the file and the mapping (15.23.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Identitaetsfehler {
    /// The mapping asks for the file, and it is missing or cannot be read.
    Fehlt,
    /// The file does not have the form of 15.23.2.
    Ungueltig,
    /// The time is at or after `gueltig_bis`.
    Abgelaufen,
    /// `teams` names a key that is no group of the level team; the company default is invalid.
    TeamUnbekannt,
}

impl Identitaetsfehler {
    /// Every code, in the order of the table of 15.23.5.
    pub const ALLE: [Identitaetsfehler; 4] = [
        Identitaetsfehler::Fehlt,
        Identitaetsfehler::Ungueltig,
        Identitaetsfehler::Abgelaufen,
        Identitaetsfehler::TeamUnbekannt,
    ];

    /// The fixed text of the code.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Identitaetsfehler::Fehlt => "identitaet.fehlt",
            Identitaetsfehler::Ungueltig => "identitaet.ungueltig",
            Identitaetsfehler::Abgelaufen => "identitaet.abgelaufen",
            Identitaetsfehler::TeamUnbekannt => "identitaet.team_unbekannt",
        }
    }

    /// The line of the code for the audit log: kind and code, never content of the file.
    #[must_use]
    pub fn zeile(self) -> Value {
        json!({"art": ZEILE_CODE, "code": self.text()})
    }
}

/// A group of the identity service: its source and its stable identifier there. `name` is only for display and never decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gruppe {
    /// The source, the namespace of the identifier.
    pub quelle: String,
    /// The stable identifier in the source.
    pub kennung: String,
    /// The display name, if given.
    pub name: Option<String>,
}

impl Gruppe {
    /// `true` if both name the same group: the same source and the same identifier; the name does not count.
    #[must_use]
    pub fn gleich(&self, andere: &Gruppe) -> bool {
        self.quelle == andere.quelle && self.kennung == andere.kennung
    }
}

/// One entry of `konten`: the account at the computer with its platform id, the verified person (issuer and subject of OIDC), and
/// the groups. The connector binds the platform id to issuer and subject; the product checks the platform id against the system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Konto {
    /// The account at the computer (user name), in the form of the list of admin accounts.
    pub konto: String,
    /// The platform id of the account: `uid-<uid>` under Linux, `sid-<SID in lower case>` under Windows.
    pub konto_id: String,
    /// The verified issuer of the person (`iss`).
    pub aussteller: String,
    /// The verified subject of the person at that issuer (`sub`).
    pub subjekt: String,
    /// The groups of the person.
    pub gruppen: Vec<Gruppe>,
}

/// The loaded file (15.23.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identitaet {
    /// `anschluss`, the name of the connector.
    pub anschluss: String,
    /// `erstellt` in milliseconds since 1970.
    pub erstellt_ms: i64,
    /// `gueltig_bis` in milliseconds since 1970.
    pub gueltig_bis_ms: i64,
    /// The entries of `konten`, in the order of the file.
    pub konten: Vec<Konto>,
}

/// The milliseconds since 1970 of a time of RFC 3339 in UTC in the form `JJJJ-MM-TTThh:mm:ssZ` or `JJJJ-MM-TTThh:mm:ss.mmmZ`
/// (decision of the contract owner, 18.12.2026); any other form, an offset or a date outside the calendar is `None`.
#[must_use]
pub fn zeit_ms(text: &str) -> Option<i64> {
    if text.len() == 20 && text.ends_with('Z') {
        formate::kette::text_zeit(&format!("{}.000Z", text.get(..19)?))
    } else {
        formate::kette::text_zeit(text)
    }
}

/// `true` for a text of 1 to `max` characters without a control character.
#[must_use]
pub fn ist_text(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.chars().count()) && !s.chars().any(char::is_control)
}

fn text(o: &Map<String, Value>, k: &str, max: usize) -> Option<String> {
    let s = o.get(k)?.as_str()?;
    ist_text(s, max).then(|| s.to_owned())
}

fn genau(o: &Map<String, Value>, schluessel: &[&str]) -> bool {
    o.len() == schluessel.len() && schluessel.iter().all(|k| o.contains_key(*k))
}

/// A group object: `quelle` and `kennung`, optional `name`, and the further keys `mehr`; no other key.
fn gruppe(w: &Value, mehr: &[&str]) -> Option<Gruppe> {
    let o = w.as_object()?;
    if o.keys().any(|k| {
        !matches!(k.as_str(), "quelle" | "kennung" | "name") && !mehr.contains(&k.as_str())
    }) {
        return None;
    }
    let name = match o.get("name") {
        None => None,
        Some(_) => Some(text(o, "name", KENNUNG_MAX)?),
    };
    Some(Gruppe {
        quelle: text(o, "quelle", QUELLE_MAX)?,
        kennung: text(o, "kennung", KENNUNG_MAX)?,
        name,
    })
}

/// A list of at most [`GRUPPEN_MAX`] group objects, each pair of source and identifier once.
pub(crate) fn gruppen(w: &Value) -> Option<Vec<Gruppe>> {
    let liste = w.as_array()?;
    if liste.len() > GRUPPEN_MAX {
        return None;
    }
    let mut aus: Vec<Gruppe> = Vec::with_capacity(liste.len());
    for x in liste {
        let g = gruppe(x, &[])?;
        if aus.iter().any(|a| a.gleich(&g)) {
            return None;
        }
        aus.push(g);
    }
    Some(aus)
}

fn konto(w: &Value) -> Option<Konto> {
    let e = w.as_object()?;
    if !genau(e, &["konto", "konto_id", "person", "gruppen"]) {
        return None;
    }
    let konto = e["konto"].as_str()?;
    let person = e["person"].as_object()?;
    if !vorgabe::ist_konto(konto) || !genau(person, &["aussteller", "subjekt"]) {
        return None;
    }
    Some(Konto {
        konto: konto.to_owned(),
        konto_id: text(e, "konto_id", QUELLE_MAX)?,
        aussteller: text(person, "aussteller", QUELLE_MAX)?,
        subjekt: text(person, "subjekt", KENNUNG_MAX)?,
        gruppen: gruppen(&e["gruppen"])?,
    })
}

fn form(inhalt: &Value) -> Option<Identitaet> {
    let o = inhalt.as_object()?;
    if !genau(
        o,
        &["fassung", "anschluss", "erstellt", "gueltig_bis", "konten"],
    ) || o["fassung"].as_u64() != Some(FASSUNG)
    {
        return None;
    }
    let anschluss = text(o, "anschluss", ANSCHLUSS_MAX)?;
    let erstellt_ms = zeit_ms(o["erstellt"].as_str()?)?;
    let gueltig_bis_ms = zeit_ms(o["gueltig_bis"].as_str()?)?;
    if erstellt_ms > gueltig_bis_ms || gueltig_bis_ms - erstellt_ms > GUELTIG_MAX_MS {
        return None;
    }
    let liste = o["konten"].as_array()?;
    if liste.len() > KONTEN_MAX {
        return None;
    }
    let mut konten: Vec<Konto> = Vec::with_capacity(liste.len());
    for e in liste {
        let k = konto(e)?;
        if konten.iter().any(|x| {
            x.konto == k.konto
                || x.konto_id == k.konto_id
                || (x.aussteller == k.aussteller && x.subjekt == k.subjekt)
        }) {
            return None;
        }
        konten.push(k);
    }
    Some(Identitaet {
        anschluss,
        erstellt_ms,
        gueltig_bis_ms,
        konten,
    })
}

/// The form of the file (15.23.2): at most 16 MiB, strict JSON, the fields and limits of the table.
///
/// # Errors
/// [`Identitaetsfehler::Ungueltig`].
pub fn laden(bytes: &[u8]) -> Result<Identitaet, Identitaetsfehler> {
    if bytes.len() > GRENZE_DATEI {
        return Err(Identitaetsfehler::Ungueltig);
    }
    json::streng_lesen(bytes)
        .as_ref()
        .and_then(form)
        .ok_or(Identitaetsfehler::Ungueltig)
}

/// The file at the time `jetzt_ms`: `bytes` is `None` when it is missing or cannot be read.
///
/// # Errors
/// [`Identitaetsfehler::Fehlt`], [`Identitaetsfehler::Ungueltig`] (also when `erstellt` lies after `jetzt_ms`: a file from the
/// future), or [`Identitaetsfehler::Abgelaufen`] when `jetzt_ms` is at or after `gueltig_bis`.
pub fn pruefen(bytes: Option<&[u8]>, jetzt_ms: i64) -> Result<Identitaet, Identitaetsfehler> {
    let d = laden(bytes.ok_or(Identitaetsfehler::Fehlt)?)?;
    if d.erstellt_ms > jetzt_ms {
        return Err(Identitaetsfehler::Ungueltig);
    }
    if jetzt_ms >= d.gueltig_bis_ms {
        return Err(Identitaetsfehler::Abgelaufen);
    }
    Ok(d)
}

/// The mapping of the company default (15.23.3), only when `datei` is true.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Abbildung {
    /// Groups whose members are admins.
    pub admins: Vec<Gruppe>,
    /// Groups whose members have the role `einsicht`.
    pub einsicht: Vec<Gruppe>,
    /// Group of the identity service to the key of a group of the level team, in the order of the company default.
    pub teams: Vec<(Gruppe, String)>,
    /// Groups whose members have the role `freigabe` (Nachtrag 18.12.2026, 15.23.4 rule 8).
    pub freigabe: Vec<Gruppe>,
    /// The option `freigaberolle`: when `true`, only the role `freigabe` may give a release of a request (DI-L6), an admin alone may
    /// not; default `false` (Nachtrag 18.12.2026).
    pub freigaberolle: bool,
}

impl Abbildung {
    /// The field `identitaet` of the content of the company default: `Ok(None)` without the field or with `datei: false`.
    /// The field is an object with `datei` (a switch) and, each optional, `admins`, `einsicht` and `freigabe` (lists of group
    /// objects), `teams` (a list of group objects with the key `gruppe` of a group of the level team) and `freigaberolle` (a switch,
    /// default `false`); no other key, each group once per list (decision of the contract owner, 18.12.2026). `freigaberolle: true`
    /// with `datei: false` is an error: nobody could have the role.
    ///
    /// # Errors
    /// `Err(())` for any other form; the loader makes it `firmenvorgabe.ladefehler`.
    #[allow(clippy::result_unit_err)]
    pub fn aus_vorgabe(inhalt: &Value) -> Result<Option<Abbildung>, ()> {
        let Some(feld) = inhalt.get(FELD) else {
            return Ok(None);
        };
        let o = feld.as_object().ok_or(())?;
        if o.keys().any(|k| {
            !matches!(
                k.as_str(),
                "datei" | "admins" | "einsicht" | "teams" | "freigabe" | "freigaberolle"
            )
        }) {
            return Err(());
        }
        let datei = o.get("datei").and_then(Value::as_bool).ok_or(())?;
        let liste = |k: &str| match o.get(k) {
            None => Ok(Vec::new()),
            Some(w) => gruppen(w).ok_or(()),
        };
        let admins = liste("admins")?;
        let einsicht = liste("einsicht")?;
        let freigabe = liste("freigabe")?;
        let freigaberolle = match o.get("freigaberolle") {
            None => false,
            Some(w) => w.as_bool().ok_or(())?,
        };
        if freigaberolle && !datei {
            return Err(());
        }
        let mut teams: Vec<(Gruppe, String)> = Vec::new();
        if let Some(t) = o.get("teams") {
            let t = t.as_array().ok_or(())?;
            if t.len() > GRUPPEN_MAX {
                return Err(());
            }
            for x in t {
                let g = gruppe(x, &["gruppe"]).ok_or(())?;
                let ziel = x.get("gruppe").and_then(Value::as_str).ok_or(())?;
                if ziel.is_empty() || teams.iter().any(|(a, _)| a.gleich(&g)) {
                    return Err(());
                }
                teams.push((g, ziel.to_owned()));
            }
        }
        Ok(datei.then_some(Abbildung {
            admins,
            einsicht,
            teams,
            freigabe,
            freigaberolle,
        }))
    }
}

/// The roles that follow from the file, as pseudonyms.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rollen {
    /// Every admin: with a valid file the members of an admin group alone; without one the list of admin accounts of the company
    /// default (emergency, 15.23.4 rule 7).
    pub admins: Vec<String>,
    /// The members of a group of `einsicht`.
    pub einsicht: Vec<String>,
    /// The members of a group of `freigabe` (rule 8).
    pub freigabe: Vec<String>,
    /// The admins of the list of accounts while there is no valid file: each use of their right is an emergency (rule 7); empty
    /// with a valid file.
    pub notfall: Vec<String>,
}

fn mitglieder(
    d: &Identitaet,
    gruppen: &[&Gruppe],
    pseudonym: &mut impl FnMut(&str, &str) -> Option<String>,
    aus: &mut Vec<String>,
) {
    for k in &d.konten {
        if k.konto.starts_with('_')
            || !k
                .gruppen
                .iter()
                .any(|x| gruppen.iter().any(|g| g.gleich(x)))
        {
            continue;
        }
        if let Some(p) = pseudonym(&k.konto, &k.konto_id).filter(|p| katalog::ist_pseudonym(p))
            && !aus.contains(&p)
        {
            aus.push(p);
        }
    }
}

/// Applies the mapping to `stand` (15.23.4). `aktuell` is the file that counts now (`None` after [`pruefen`] failed), `letzter`
/// the last valid file before it. `pseudonym` maps an account with its platform id to the pseudonym of its person (15.2); it gives
/// `None` when the system knows the account under another platform id (a colliding account, 15.23.2).
///
/// - With a valid file `aktuell`, `stand.admins` holds the members of an admin group of `aktuell` alone; the admins of the list
///   of accounts count only without one, as an emergency, and are then the returned `notfall` (rule 7, Nachtrag 18.12.2026).
/// - The returned `einsicht` and `freigabe` hold the members of a group of `einsicht` and of `freigabe` of `aktuell`.
/// - Every group of the level team named in `teams` gets as members the accounts of `aktuell` (else of `letzter`) in a group that
///   maps to it; without any valid file its members of the company file stay.
/// - Groups match by source and identifier alone ([`Gruppe::gleich`]).
/// - An account with `_` at the start or without a pseudonym gets nothing (OPEN 11, DI-L11 point 4).
///
/// # Errors
/// [`Identitaetsfehler::TeamUnbekannt`] when `teams` names a key that is not in `stand.gruppen`; `stand` is unchanged then.
pub fn anwenden(
    stand: &mut Stand,
    abbildung: &Abbildung,
    aktuell: Option<&Identitaet>,
    letzter: Option<&Identitaet>,
    mut pseudonym: impl FnMut(&str, &str) -> Option<String>,
) -> Result<Rollen, Identitaetsfehler> {
    if abbildung
        .teams
        .iter()
        .any(|(_, k)| !stand.gruppen.iter().any(|(g, _)| g == k))
    {
        return Err(Identitaetsfehler::TeamUnbekannt);
    }
    let mut einsicht = Vec::new();
    let mut freigabe = Vec::new();
    let mut notfall = Vec::new();
    if let Some(d) = aktuell {
        stand.admins.clear();
        let admins: Vec<&Gruppe> = abbildung.admins.iter().collect();
        mitglieder(d, &admins, &mut pseudonym, &mut stand.admins);
        let e: Vec<&Gruppe> = abbildung.einsicht.iter().collect();
        mitglieder(d, &e, &mut pseudonym, &mut einsicht);
        let f: Vec<&Gruppe> = abbildung.freigabe.iter().collect();
        mitglieder(d, &f, &mut pseudonym, &mut freigabe);
    } else {
        notfall.clone_from(&stand.admins);
    }
    if let Some(d) = aktuell.or(letzter) {
        for (g, m) in &mut stand.gruppen {
            let quellen: Vec<&Gruppe> = abbildung
                .teams
                .iter()
                .filter(|(_, k)| k == g)
                .map(|(q, _)| q)
                .collect();
            if !quellen.is_empty() {
                m.clear();
                mitglieder(d, &quellen, &mut pseudonym, m);
            }
        }
    }
    Ok(Rollen {
        admins: stand.admins.clone(),
        einsicht,
        freigabe,
        notfall,
    })
}

/// The code when the option `freigaberolle` is on and `wer` lacks the role `freigabe` (15.23.4 rule 8; the service gives it as the
/// reason of the refusal of a release, contract `dienst` DI-L6).
pub const FREIGABEROLLE_FEHLT: &str = "dienst.freigaberolle_fehlt";

/// The code when a company default is configured but did not load: the service gives no release at all, so a broken company default
/// never switches the option `freigaberolle` off (15.23.4 rule 8, decision of 18.12.2026: fail closed).
pub const VORGABE_UNGUELTIG: &str = "dienst.vorgabe_ungueltig";

/// Rule 8 (Nachtrag 18.12.2026): may `wer` give a release of a request? Without the field `identitaet` or with the option
/// `freigaberolle` off, the role does not count (as before). With the option on, only a member of `freigabe` (the members of a
/// group of `freigabe` of the valid file, [`Rollen::freigabe`]) may; an admin alone may not, and without a valid file nobody may.
///
/// # Errors
/// [`FREIGABEROLLE_FEHLT`].
pub fn freigabe_pruefen(
    abbildung: Option<&Abbildung>,
    freigabe: &[String],
    wer: &str,
) -> Result<(), &'static str> {
    if abbildung.is_none_or(|a| !a.freigaberolle) || freigabe.iter().any(|p| p == wer) {
        Ok(())
    } else {
        Err(FREIGABEROLLE_FEHLT)
    }
}

fn rollen_von(r: &Rollen, wer: &str) -> Vec<&'static str> {
    let mut aus = Vec::new();
    if r.admins.iter().any(|a| a == wer) {
        aus.push("admin");
    }
    if r.einsicht.iter().any(|a| a == wer) {
        aus.push("einsicht");
    }
    if r.freigabe.iter().any(|a| a == wer) {
        aus.push("freigabe");
    }
    aus
}

/// The lines of the changes of the effective roles from `alt` to `neu` (15.23.4, rule 4): one line per pseudonym whose roles
/// differ, sorted by pseudonym, `{"art": "identitaet.rolle", "wer", "alt", "neu"}` with the roles `admin`, `einsicht` and `freigabe` (an empty
/// list is a user without a role). No account, no identifier, no group name.
#[must_use]
pub fn wechsel(alt: &Rollen, neu: &Rollen) -> Vec<Value> {
    let mut alle: Vec<&str> = alt
        .admins
        .iter()
        .chain(&alt.einsicht)
        .chain(&alt.freigabe)
        .chain(&neu.admins)
        .chain(&neu.einsicht)
        .chain(&neu.freigabe)
        .map(String::as_str)
        .collect();
    alle.sort_unstable();
    alle.dedup();
    alle.into_iter()
        .filter_map(|p| {
            let (a, n) = (rollen_von(alt, p), rollen_von(neu, p));
            (a != n).then(|| json!({"art": ZEILE_ROLLE, "wer": p, "alt": a, "neu": n}))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = "ps_00000000000000000000000000000d01";
    const Q: &str = "ps_00000000000000000000000000000d02";

    fn g(quelle: &str, kennung: &str, name: &str) -> Value {
        json!({"quelle": quelle, "kennung": kennung, "name": name})
    }

    fn k(konto: &str, person: &str, gruppen: &[Value]) -> Value {
        json!({"konto": konto, "konto_id": format!("uid-{person}"),
               "person": {"aussteller": "https://anmeldung.example/realms/firma", "subjekt": person},
               "gruppen": gruppen})
    }

    fn datei(konten: &Value) -> Vec<u8> {
        serde_json::to_vec(
            &json!({"fassung": 1, "anschluss": "verzeichnis", "erstellt": "2026-12-18T08:00:00Z",
            "gueltig_bis": "2026-12-18T08:15:00Z", "konten": konten}),
        )
        .expect("bytes")
    }

    /// The system knows konto-p as uid-u1 and konto-q as uid-u2.
    fn zu(k: &str, id: &str) -> Option<String> {
        match (k, id) {
            ("konto-p", "uid-u1") => Some(P.to_owned()),
            ("konto-q", "uid-u2") => Some(Q.to_owned()),
            _ => None,
        }
    }

    fn stand() -> Stand {
        Stand {
            gruppen: vec![("g-team-a".to_owned(), vec!["ps_alt".to_owned()])],
            ..Stand::default()
        }
    }

    fn abb() -> Abbildung {
        Abbildung::aus_vorgabe(&json!({"identitaet": {"datei": true,
            "admins": [{"quelle": "ad", "kennung": "S-1-5-21-1-1104", "name": "wb-admins"}],
            "einsicht": [{"quelle": "ad", "kennung": "S-1-5-21-1-1105"}],
            "teams": [{"quelle": "ad", "kennung": "S-1-5-21-1-1201", "gruppe": "g-team-a"}]}}))
        .expect("form")
        .expect("datei")
    }

    #[test]
    fn codes_und_zeiten() {
        assert_eq!(
            Identitaetsfehler::ALLE.map(Identitaetsfehler::text),
            [
                "identitaet.fehlt",
                "identitaet.ungueltig",
                "identitaet.abgelaufen",
                "identitaet.team_unbekannt"
            ]
        );
        assert_eq!(zeit_ms("1970-01-01T00:00:01Z"), Some(1000));
        assert_eq!(zeit_ms("1970-01-01T00:00:01.500Z"), Some(1500));
        for schlecht in [
            "1970-01-01T00:00:01+00:00",
            "1970-01-01 00:00:01Z",
            "2026-02-31T00:00:00Z",
            "",
        ] {
            assert_eq!(zeit_ms(schlecht), None, "{schlecht}");
        }
        assert!(
            ist_text(&"x".repeat(256), KENNUNG_MAX) && !ist_text(&"x".repeat(257), KENNUNG_MAX)
        );
        assert!(!ist_text("", KENNUNG_MAX) && !ist_text("a\nb", KENNUNG_MAX));
    }

    #[test]
    fn form_der_datei() {
        let gut = datei(&json!([k("konto-p", "u1", &[g("ad", "S-1", "wb-admins")])]));
        let d = laden(&gut).expect("valid");
        assert_eq!(d.konten.len(), 1);
        assert_eq!(d.konten[0].gruppen[0].name.as_deref(), Some("wb-admins"));
        assert_eq!(laden(&datei(&json!([]))).map(|d| d.konten.len()), Ok(0));
        // the same identifier in two sources is two groups; without a name a group is valid
        assert!(
            laden(&datei(&json!([k(
                "konto-p",
                "u1",
                &[
                    g("ad", "S-1", "a"),
                    g("oidc", "S-1", "a"),
                    json!({"quelle": "ad", "kennung": "S-2"})
                ]
            )])))
            .is_ok()
        );
        for schlecht in [
            datei(&json!([k("konto-p", "u1", &[g("ad", "S-1", "a"), g("ad", "S-1", "b")])])),
            datei(&json!([k("Konto", "u1", &[])])),
            datei(&json!([k("konto-p", "u1", &[]), k("konto-p", "u2", &[])])),
            datei(&json!([k("konto-p", "u1", &[]), k("konto-q", "u1", &[])])),
            datei(&json!([k("konto-p", "u1", &[]), {"konto": "konto-q", "konto_id": "uid-u1",
                "person": {"aussteller": "i", "subjekt": "u2"}, "gruppen": []}])),
            datei(&json!([{"konto": "konto-p", "person": {"aussteller": "i", "subjekt": "u"}, "gruppen": []}])),
            datei(&json!([{"konto": "konto-p", "konto_id": "uid-1", "person": {"aussteller": "i"}, "gruppen": []}])),
            datei(&json!([{"konto": "konto-p", "konto_id": "uid-1", "person": {"quelle": "i", "kennung": "u"}, "gruppen": []}])),
            datei(&json!([{"konto": "konto-p", "konto_id": "", "person": {"aussteller": "i", "subjekt": "u"}, "gruppen": []}])),
            datei(&json!([k("konto-p", "u1", &[json!({"quelle": "ad"})])])),
            datei(&json!([k("konto-p", "u1", &[json!({"quelle": "ad", "kennung": "", "name": "a"})])])),
            datei(&json!([k("konto-p", "u1", &[json!({"quelle": "ad", "kennung": "S", "x": 1})])])),
            datei(&json!([k("konto-p", "u1", &[json!("wb-admins")])])),
            datei(&json!({})),
            br#"{"fassung": 2, "anschluss": "q", "erstellt": "2026-12-18T08:00:00Z", "gueltig_bis": "2026-12-18T08:15:00Z", "konten": []}"#.to_vec(),
            br#"{"fassung": 1, "anschluss": "q", "erstellt": "2026-12-20T08:00:00Z", "gueltig_bis": "2026-12-18T08:15:00Z", "konten": []}"#.to_vec(),
            br#"{"fassung": 1, "anschluss": "", "erstellt": "2026-12-18T08:00:00Z", "gueltig_bis": "2026-12-18T08:15:00Z", "konten": []}"#.to_vec(),
            br#"{"fassung": 1, "fassung": 1, "anschluss": "q", "erstellt": "2026-12-18T08:00:00Z", "gueltig_bis": "2026-12-18T08:15:00Z", "konten": []}"#.to_vec(),
            br#"{"fassung": 1, "anschluss": "q", "erstellt": "2026-12-18T08:00:00Z", "gueltig_bis": "2026-12-18T08:15:00.001Z", "konten": []}"#.to_vec(),
            b"{".to_vec(),
            vec![b' '; GRENZE_DATEI + 1],
        ] {
            assert_eq!(
                laden(&schlecht),
                Err(Identitaetsfehler::Ungueltig),
                "{}",
                String::from_utf8_lossy(&schlecht[..schlecht.len().min(200)])
            );
        }
    }

    #[test]
    fn frist_und_fehlen() {
        let b = datei(&json!([]));
        let bis = zeit_ms("2026-12-18T08:15:00Z").expect("time");
        let erstellt = zeit_ms("2026-12-18T08:00:00Z").expect("time");
        assert!(pruefen(Some(&b), bis - 1).is_ok());
        assert!(pruefen(Some(&b), erstellt).is_ok());
        assert_eq!(
            pruefen(Some(&b), erstellt - 1),
            Err(Identitaetsfehler::Ungueltig),
            "from the future"
        );
        assert_eq!(pruefen(Some(&b), bis), Err(Identitaetsfehler::Abgelaufen));
        assert_eq!(pruefen(None, 0), Err(Identitaetsfehler::Fehlt));
        assert_eq!(pruefen(Some(b"x"), 0), Err(Identitaetsfehler::Ungueltig));
    }

    #[test]
    fn form_der_abbildung() {
        assert_eq!(Abbildung::aus_vorgabe(&json!({})), Ok(None));
        assert_eq!(
            Abbildung::aus_vorgabe(
                &json!({"identitaet": {"datei": false, "admins": [g("ad", "S", "x")]}})
            ),
            Ok(None)
        );
        assert_eq!(
            Abbildung::aus_vorgabe(&json!({"identitaet": {"datei": true}})),
            Ok(Some(Abbildung::default()))
        );
        for schlecht in [
            json!({"identitaet": {}}),
            json!({"identitaet": {"datei": "ja"}}),
            json!({"identitaet": {"datei": true, "x": 1}}),
            json!({"identitaet": {"datei": true, "admins": ["wb-admins"]}}),
            json!({"identitaet": {"datei": true, "admins": [g("ad", "S", "a"), g("ad", "S", "b")]}}),
            json!({"identitaet": {"datei": true, "admins": [{"quelle": "ad", "kennung": "S", "gruppe": "g"}]}}),
            json!({"identitaet": {"datei": true, "teams": {"a": "g"}}}),
            json!({"identitaet": {"datei": true, "teams": [{"quelle": "ad", "kennung": "S", "gruppe": ""}]}}),
            json!({"identitaet": {"datei": true, "teams": [{"quelle": "ad", "kennung": "S"}]}}),
            json!({"identitaet": {"datei": true, "teams": [{"quelle": "ad", "kennung": "S", "gruppe": "a"},
                {"quelle": "ad", "kennung": "S", "gruppe": "b"}]}}),
            json!({"identitaet": []}),
            json!({"identitaet": {"datei": true, "freigaberolle": "ja"}}),
            json!({"identitaet": {"datei": true, "freigabe": ["wb-freigabe"]}}),
            // the option without the file: nobody could have the role
            json!({"identitaet": {"datei": false, "freigaberolle": true}}),
        ] {
            assert_eq!(Abbildung::aus_vorgabe(&schlecht), Err(()), "{schlecht}");
        }
        let a =
            Abbildung::aus_vorgabe(&json!({"identitaet": {"datei": true, "freigaberolle": true,
            "freigabe": [g("ad", "S-1-5-21-1-1301", "fachfreigabe")]}}))
            .expect("form")
            .expect("datei");
        assert!(a.freigaberolle && a.freigabe.len() == 1);
        assert_eq!(
            Abbildung::aus_vorgabe(
                &json!({"identitaet": {"datei": false, "freigaberolle": false}})
            ),
            Ok(None)
        );
    }

    #[test]
    fn freigabe_nur_mit_rolle() {
        let mut a = abb();
        let wer = [Q.to_owned()];
        assert_eq!(freigabe_pruefen(None, &[], P), Ok(()));
        assert_eq!(freigabe_pruefen(Some(&a), &[], P), Ok(()), "option off");
        a.freigaberolle = true;
        assert_eq!(freigabe_pruefen(Some(&a), &wer, Q), Ok(()));
        assert_eq!(
            freigabe_pruefen(Some(&a), &wer, P),
            Err(FREIGABEROLLE_FEHLT)
        );
        assert_eq!(
            freigabe_pruefen(Some(&a), &[], Q),
            Err(FREIGABEROLLE_FEHLT),
            "nobody has it"
        );
    }

    #[test]
    fn notfall_und_freigabe() {
        let mut a = abb();
        a.freigabe = vec![Gruppe {
            quelle: "ad".to_owned(),
            kennung: "S-1-5-21-1-1301".to_owned(),
            name: None,
        }];
        let mit_liste = || Stand {
            admins: vec![Q.to_owned()],
            ..stand()
        };
        let d = laden(&datei(&json!([
            k("konto-p", "u1", &[g("ad", "S-1-5-21-1-1104", "wb-admins")]),
            k(
                "konto-q",
                "u2",
                &[g("ad", "S-1-5-21-1-1301", "fachfreigabe")]
            )
        ])))
        .expect("valid");
        // with a valid file only the admins of the file count; the list of accounts is no right
        let mut s = mit_liste();
        let r = anwenden(&mut s, &a, Some(&d), None, zu).expect("applied");
        assert_eq!(r.admins, vec![P.to_owned()]);
        assert_eq!(s.admins, vec![P.to_owned()]);
        assert_eq!(r.freigabe, vec![Q.to_owned()]);
        assert_eq!(r.notfall, Vec::<String>::new());
        // without a valid file the list counts as an emergency, and nobody has the role freigabe
        let mut s = mit_liste();
        let r0 = anwenden(&mut s, &a, None, Some(&d), zu).expect("applied");
        assert_eq!(r0.admins, vec![Q.to_owned()]);
        assert_eq!(r0.notfall, vec![Q.to_owned()]);
        assert_eq!(r0.freigabe, Vec::<String>::new());
        assert_eq!(
            wechsel(&r, &r0),
            vec![
                json!({"art": ZEILE_ROLLE, "wer": P, "alt": ["admin"], "neu": []}),
                json!({"art": ZEILE_ROLLE, "wer": Q, "alt": ["freigabe"], "neu": ["admin"]}),
            ]
        );
    }

    #[test]
    fn wirkung_und_entzug() {
        let d = laden(&datei(&json!([
            k(
                "konto-p",
                "u1",
                &[
                    g("ad", "S-1-5-21-1-1104", "neuer-name"),
                    g("ad", "S-1-5-21-1-1105", "x")
                ]
            ),
            k(
                "konto-q",
                "u2",
                &[g("ad", "S-1-5-21-1-1201", "abteilung-a")]
            ),
            k("_svc", "u3", &[g("ad", "S-1-5-21-1-1104", "wb-admins")]),
            k("konto-x", "u4", &[g("ad", "S-1-5-21-1-1104", "wb-admins")])
        ])))
        .expect("valid");
        let mut s = stand();
        let r = anwenden(&mut s, &abb(), Some(&d), None, zu).expect("applied");
        assert_eq!(
            r.admins,
            vec![P.to_owned()],
            "the renamed group keeps its role"
        );
        assert_eq!(r.einsicht, vec![P.to_owned()]);
        assert_eq!(s.gruppe_des(Q), Some("g-team-a"));
        assert_eq!(s.gruppe_des("ps_alt"), None, "members come from the file");
        // a colliding account: the file names konto-p with the platform id of another account
        let kollision = laden(&datei(&json!([{"konto": "konto-p", "konto_id": "uid-u9",
            "person": {"aussteller": "i", "subjekt": "u1"}, "gruppen": [g("ad", "S-1-5-21-1-1104", "wb-admins")]}])))
        .expect("valid");
        let mut sk = stand();
        let rk = anwenden(&mut sk, &abb(), Some(&kollision), None, zu).expect("applied");
        assert_eq!(rk.admins, Vec::<String>::new());
        // the old name on another identifier, and the identifier in another source: no role
        let fremd = laden(&datei(&json!([
            k("konto-p", "u1", &[g("ad", "S-1-5-21-1-9999", "wb-admins")]),
            k(
                "konto-q",
                "u2",
                &[g("oidc", "S-1-5-21-1-1104", "wb-admins")]
            )
        ])))
        .expect("valid");
        let mut s2 = stand();
        let r2 = anwenden(&mut s2, &abb(), Some(&fremd), None, zu).expect("applied");
        assert_eq!(r2, Rollen::default());
        // the file is gone: no rights from it, the team stays as in the last valid file
        let mut ohne = stand();
        let r0 = anwenden(&mut ohne, &abb(), None, Some(&d), zu).expect("applied");
        assert_eq!(r0, Rollen::default());
        assert_eq!(ohne.gruppe_des(Q), Some("g-team-a"));
        // never a valid file: the members of the company file stay
        let mut nie = stand();
        anwenden(&mut nie, &abb(), None, None, zu).expect("applied");
        assert_eq!(nie.gruppe_des("ps_alt"), Some("g-team-a"));
        let z = wechsel(&r, &r0);
        assert_eq!(
            z,
            vec![json!({"art": ZEILE_ROLLE, "wer": P, "alt": ["admin", "einsicht"], "neu": []})]
        );
        assert_eq!(wechsel(&r, &r), Vec::<Value>::new());
    }

    #[test]
    fn unbekanntes_team() {
        let mut s = Stand::default();
        assert_eq!(
            anwenden(&mut s, &abb(), None, None, zu),
            Err(Identitaetsfehler::TeamUnbekannt)
        );
        assert_eq!(
            Identitaetsfehler::TeamUnbekannt.zeile(),
            json!({"art": "identitaet.code", "code": "identitaet.team_unbekannt"})
        );
    }
}

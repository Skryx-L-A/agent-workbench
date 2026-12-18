//! What the service part reads from `halter.json` in step 2 of its start (contract 8, section 17a.10, point 3): the accounts of
//! the persons it serves (the list of its pipe), the own role `bruecke` and the path rules of each target, against which it
//! checks every request a second time (B2, point 6). The holder checks the whole form of its file itself (holder contract,
//! section 2.2a); the service checks the closed top level and every part it uses, and refuses everything else. Pure.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::json::lies_streng;

/// Largest `halter.json` in bytes (as the holder).
pub const GROESSE_MAX: usize = 1 << 20;
/// Most entries of `konten` (point 3, step 2).
pub const KONTEN_MAX: usize = 64;
/// Most rules of a target (as the holder).
pub const REGELN_MAX: usize = 32;
/// The keys of `halter.json`, closed.
const OBEN: [&str; 6] = ["fassung", "konten", "rollen", "ziele", "server", "kids"];

/// The rules of the targets and the accounts, as the service holds them after its start.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Regeln {
    /// The SIDs of the persons (keys of `konten`).
    pub konten: BTreeSet<String>,
    /// Each target to its rules, each as method and path (`GET /models`).
    pub ziele: BTreeMap<String, Vec<(String, String)>>,
}

/// What follows the reading of `halter.json` (point 3, steps 2 and 2a).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gelesen {
    /// At least one account: the pipe for these accounts.
    Dienst(Regeln),
    /// No account: the start form, `SERVICE_RUNNING` without a pipe.
    Startform,
}

/// A rule `<METHODE> <pfad>` of `pfade`: an upper-case method, one space and a path of the rule form (`/*`, a path of segments
/// `[A-Za-z0-9._~-]+`, or such a path with `/*` at its end).
#[must_use]
pub fn regel_form(r: &str) -> Option<(String, String)> {
    let (m, p) = r.split_once(' ')?;
    let m_gut = (1..=16).contains(&m.len()) && m.bytes().all(|c| c.is_ascii_uppercase());
    let segment = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(&c))
    };
    let stamm = p.strip_suffix("/*").unwrap_or(p);
    let p_gut = p == "/*"
        || (p.len() <= 512
            && stamm
                .strip_prefix('/')
                .is_some_and(|rest| rest.split('/').all(segment)));
    (m_gut && p_gut).then(|| (m.to_owned(), p.to_owned()))
}

/// Whether the rule path `regel` fits `pfad`: `/*` every path, `/x/*` the subtree `/x/…`, else exactly (as the holder).
#[must_use]
pub fn passt(regel: &str, pfad: &str) -> bool {
    if regel == "/*" {
        return true;
    }
    match regel.strip_suffix('*') {
        Some(stamm) if stamm.ends_with('/') => pfad.starts_with(stamm),
        _ => pfad == regel,
    }
}

impl Regeln {
    /// The rules of the targets, `ziel` to rules `<METHODE> <pfad>`; a rule without the form is left out. For the tests and for
    /// a caller that has the rules already.
    #[must_use]
    pub fn aus(ziele: &BTreeMap<String, Vec<String>>, konten: &[&str]) -> Self {
        Self {
            konten: konten.iter().map(|k| (*k).to_owned()).collect(),
            ziele: ziele
                .iter()
                .map(|(z, r)| (z.clone(), r.iter().filter_map(|r| regel_form(r)).collect()))
                .collect(),
        }
    }

    /// Whether `halter.json` knows the target.
    #[must_use]
    pub fn kennt(&self, ziel: &str) -> bool {
        self.ziele.contains_key(ziel)
    }

    /// The path of the first rule of `ziel` with `methode` that fits `pfad`, or `None`.
    #[must_use]
    pub fn regel(&self, ziel: &str, methode: &str, pfad: &str) -> Option<&str> {
        self.ziele
            .get(ziel)?
            .iter()
            .find(|(m, p)| m == methode && passt(p, pfad))
            .map(|(_, p)| p.as_str())
    }
}

/// The form of an account SID of a person, the same rule as the holder under Windows (holder contract, section 2.2a):
/// `S-1-5-21-` (a local or a domain account) or `S-1-12-1-` (an account of Entra ID), then exactly four decimal parts, each
/// without a leading zero (but `0`), at most 10 digits and at most `u32::MAX`.
#[must_use]
pub fn person_sid(s: &str) -> bool {
    s.strip_prefix("S-1-5-21-")
        .or_else(|| s.strip_prefix("S-1-12-1-"))
        .is_some_and(|rest| {
            let teile: Vec<&str> = rest.split('-').collect();
            teile.len() == 4
                && teile.iter().all(|t| {
                    (1..=10).contains(&t.len())
                        && t.bytes().all(|c| c.is_ascii_digit())
                        && t.parse::<u32>().is_ok()
                        && (t.len() == 1 || !t.starts_with('0'))
                })
        })
}

fn objekt<'a>(o: &'a Map<String, Value>, k: &str) -> Option<&'a Map<String, Value>> {
    o.get(k)?.as_object()
}

/// A breach of the rules of `halter.json` (`mw.halter_konfig`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ungueltig;

/// Step 2 on the read bytes: strict JSON, an object with exactly the six keys of the holder, `fassung` 1, `konten` with at most
/// 64 SIDs of persons, each an object; every target an object with `pfade`, 1 to 32 rules of [`regel_form`]. In the start form of
/// the holder (all five objects empty) the service starts without a pipe. Otherwise `rollen.bruecke` must name the own service:
/// `aufloesen` turns the name into a SID, and it must be `eigen`; then an empty `konten` is the start form as well.
///
/// # Errors
/// [`Ungueltig`] for every breach (`mw.halter_konfig`).
pub fn lesen(
    bytes: &[u8],
    eigen: &str,
    aufloesen: impl Fn(&str) -> Option<String>,
) -> Result<Gelesen, Ungueltig> {
    if bytes.len() > GROESSE_MAX {
        return Err(Ungueltig);
    }
    let v = lies_streng(bytes).ok_or(Ungueltig)?;
    let o = v.as_object().ok_or(Ungueltig)?;
    if o.len() != OBEN.len()
        || !OBEN.iter().all(|k| o.contains_key(*k))
        || o.get("fassung") != Some(&Value::from(1))
    {
        return Err(Ungueltig);
    }
    let (konten, rollen, ziele) = (
        objekt(o, "konten").ok_or(Ungueltig)?,
        objekt(o, "rollen").ok_or(Ungueltig)?,
        objekt(o, "ziele").ok_or(Ungueltig)?,
    );
    let (server, kids) = (
        objekt(o, "server").ok_or(Ungueltig)?,
        objekt(o, "kids").ok_or(Ungueltig)?,
    );
    if konten.is_empty()
        && rollen.is_empty()
        && ziele.is_empty()
        && server.is_empty()
        && kids.is_empty()
    {
        return Ok(Gelesen::Startform);
    }
    let bruecke = rollen
        .get("bruecke")
        .and_then(Value::as_str)
        .ok_or(Ungueltig)?;
    if aufloesen(bruecke).as_deref() != Some(eigen) {
        return Err(Ungueltig);
    }
    if konten.len() > KONTEN_MAX || !konten.iter().all(|(k, w)| person_sid(k) && w.is_object()) {
        return Err(Ungueltig);
    }
    let mut regeln = Regeln {
        konten: konten.keys().cloned().collect(),
        ziele: BTreeMap::new(),
    };
    for (name, z) in ziele {
        let pfade = z
            .as_object()
            .and_then(|z| z.get("pfade"))
            .and_then(Value::as_array)
            .ok_or(Ungueltig)?;
        if !(1..=REGELN_MAX).contains(&pfade.len()) {
            return Err(Ungueltig);
        }
        let liste = pfade
            .iter()
            .map(|r| r.as_str().and_then(regel_form))
            .collect::<Option<Vec<_>>>()
            .ok_or(Ungueltig)?;
        regeln.ziele.insert(name.clone(), liste);
    }
    if regeln.konten.is_empty() {
        return Ok(Gelesen::Startform);
    }
    Ok(Gelesen::Dienst(regeln))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EIGEN: &str = "S-1-5-80-1-2-3-4-5";
    const GUT: &str = r#"{"fassung":1,"konten":{"S-1-5-21-1000-1000-1000-1001":{"person":null}},"rollen":{"bruecke":"NT SERVICE\\wb-modellweg"},"ziele":{"api.individual.githubcopilot.com":{"host":"api.individual.githubcopilot.com","port":443,"tls":true,"praefix":"","kopf":"authorization","vorsatz":"Bearer ","schluessel":"anmeldung.copilot","pfade":["GET /models","POST /chat/completions","GET /agents/*"]}},"server":{},"kids":{}}"#;

    fn aufloesen(name: &str) -> Option<String> {
        (name == r"NT SERVICE\wb-modellweg").then(|| EIGEN.to_owned())
    }

    fn mit(alt: &str, neu: &str) -> Result<Gelesen, Ungueltig> {
        let t = GUT.replacen(alt, neu, 1);
        assert_ne!(t, GUT, "{alt}");
        lesen(t.as_bytes(), EIGEN, aufloesen)
    }

    #[test]
    fn gute_datei_gibt_konten_und_regeln() {
        let Ok(Gelesen::Dienst(r)) = lesen(GUT.as_bytes(), EIGEN, aufloesen) else {
            panic!("gut");
        };
        assert_eq!(r.konten.len(), 1);
        let z = "api.individual.githubcopilot.com";
        assert_eq!(r.regel(z, "GET", "/models"), Some("/models"));
        assert_eq!(r.regel(z, "POST", "/models"), None);
        assert_eq!(r.regel(z, "GET", "/agents/a/b"), Some("/agents/*"));
        assert_eq!(r.regel(z, "GET", "/agents"), None);
        assert_eq!(r.regel("x.example", "GET", "/models"), None);
    }

    #[test]
    fn jede_verletzung_ist_konfig() {
        for (alt, neu) in [
            (r#""fassung":1"#, r#""fassung":2"#),
            (r#""kids":{}"#, r#""kids":{},"zusatz":1"#),
            (r#""kids":{}"#, r#""kids":[]"#),
            (r"wb-modellweg", r"wb-fremd"),
            (r#""bruecke""#, r#""hub""#),
            (
                "S-1-5-21-1000-1000-1000-1001",
                "S-1-5-80-1000-1000-1000-1001",
            ),
            (r#"{"person":null}"#, "null"),
            (r#""GET /models","#, r#""GET /a/../b","#),
            (r#""GET /models","#, r#""get /models","#),
            (r#""GET /models","#, r#""GET /*/x","#),
            (
                r#""GET /models","POST /chat/completions","GET /agents/*""#,
                "",
            ),
            (r#""server":{}"#, r#""server":{},"server":{}"#),
        ] {
            assert_eq!(mit(alt, neu), Err(Ungueltig), "{neu}");
        }
        assert_eq!(lesen(b"{", EIGEN, aufloesen), Err(Ungueltig));
        assert_eq!(
            lesen(&vec![b' '; GROESSE_MAX + 1], EIGEN, aufloesen),
            Err(Ungueltig)
        );
    }

    #[test]
    fn hoechstens_64_konten() {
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
        let alt = r#""S-1-5-21-1000-1000-1000-1001":{"person":null}"#;
        assert!(matches!(mit(alt, &konten(64)), Ok(Gelesen::Dienst(r)) if r.konten.len() == 64));
        assert_eq!(mit(alt, &konten(65)), Err(Ungueltig));
    }

    #[test]
    fn startformen() {
        let leer = r#"{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}"#;
        assert_eq!(
            lesen(leer.as_bytes(), EIGEN, aufloesen),
            Ok(Gelesen::Startform)
        );
        let ohne_konten = GUT.replacen(
            r#"{"S-1-5-21-1000-1000-1000-1001":{"person":null}}"#,
            "{}",
            1,
        );
        assert_eq!(
            lesen(ohne_konten.as_bytes(), EIGEN, aufloesen),
            Ok(Gelesen::Startform)
        );
        // the role must still be the own service
        let fremd = ohne_konten.replacen("wb-modellweg", "wb-fremd", 1);
        assert_eq!(lesen(fremd.as_bytes(), EIGEN, aufloesen), Err(Ungueltig));
    }

    #[test]
    fn regeln_und_sids() {
        assert!(passt("/*", "/a"));
        assert!(passt("/a/*", "/a/b"));
        assert!(!passt("/a/*", "/a"));
        assert!(!passt("/a/*", "/ab"));
        assert!(passt("/a", "/a"));
        assert!(!passt("/a", "/a/b"));
        assert!(person_sid("S-1-5-21-1-2-3-1001"));
        assert!(!person_sid("S-1-5-21-1-2-3"));
        assert!(!person_sid("S-1-5-21-1-2-3-01"));
        assert!(!person_sid("S-1-5-21-1-2-3-99999999999"));
    }

    /// The same cases as the holder checks in its `personen_sid` (both forms, exactly four parts, no leading zero, `u32`).
    #[test]
    fn person_sid_nimmt_beide_formen_wie_der_halter() {
        for gut in [
            "S-1-5-21-1-2-3-1001",
            "S-1-12-1-1-2-3-4",
            "S-1-12-1-0-0-0-0",
            "S-1-12-1-4294967295-4294967295-4294967295-4294967295",
            "S-1-12-1-1234567890-2345678901-3456789012-4123456789",
        ] {
            assert!(person_sid(gut), "{gut}");
        }
        for schlecht in [
            "S-1-12-1-1-2-3",
            "S-1-12-1-1-2-3-4-5",
            "S-1-12-1-01-2-3-4",
            "S-1-12-1-1-2-3-04",
            "S-1-12-1-1-2-3-4294967296",
            "S-1-12-1-1-2-3-12345678901",
            "S-1-12-1-1-2-3-",
            "S-1-12-1--2-3-4",
            "S-1-12-1-1-2-3-+4",
            "S-1-12-1-1-2-3-a",
            "S-1-12-1-",
            "S-1-12-2-1-2-3-4",
            "S-1-12-1",
            "s-1-12-1-1-2-3-4",
            "S-1-5-80-1-2-3-4",
            "S-1-5-80-1-2-3-4-5",
            "S-1-5-32-545",
            "S-1-5-21-1-2-3-4-5",
            "",
        ] {
            assert!(!person_sid(schlecht), "{schlecht}");
        }
    }

    /// The rule of the holder itself (a dev dependency under Linux) and this one give the same answer on the same cases.
    #[cfg(target_os = "linux")]
    #[test]
    fn person_sid_gleich_der_regel_des_halters() {
        for fall in [
            "S-1-5-21-1-2-3-1001",
            "S-1-5-21-1-2-3",
            "S-1-5-21-1-2-3-4-5",
            "S-1-5-21-1-2-3-01",
            "S-1-5-21-1-2-3-4294967295",
            "S-1-5-21-1-2-3-4294967296",
            "S-1-12-1-1-2-3-4",
            "S-1-12-1-0-0-0-0",
            "S-1-12-1-1-2-3",
            "S-1-12-1-1-2-3-4-5",
            "S-1-12-1-01-2-3-4",
            "S-1-12-1-1-2-3-12345678901",
            "S-1-12-1-1-2-3-+4",
            "S-1-12-1--1-2-3-4",
            "S-1-12-2-1-2-3-4",
            "S-1-5-80-1-2-3-4",
            "S-1-5-32-545",
            "S-1-5-18",
            "S-1-12-1-",
            "S-1-5-21-",
            "s-1-12-1-1-2-3-4",
            "",
        ] {
            assert_eq!(
                person_sid(fall),
                halter::konfig::personen_sid(fall),
                "{fall}"
            );
        }
    }

    #[test]
    fn halter_json_mit_entra_schluessel() {
        let alt = r#""S-1-5-21-1000-1000-1000-1001":{"person":null}"#;
        let entra = r#""S-1-12-1-1000-1000-1000-1001":{"person":null}"#;
        let beide = format!("{alt},{entra}");
        assert!(matches!(
            mit(alt, entra),
            Ok(Gelesen::Dienst(r)) if r.konten.len() == 1 && r.konten.contains("S-1-12-1-1000-1000-1000-1001")
        ));
        assert!(matches!(mit(alt, &beide), Ok(Gelesen::Dienst(r)) if r.konten.len() == 2));
        for schlecht in [
            r#""S-1-12-1-1000-1000-1000":{"person":null}"#,
            r#""S-1-12-1-1000-1000-1000-1001-1":{"person":null}"#,
            r#""S-1-12-1-1000-1000-1000-01":{"person":null}"#,
            r#""S-1-12-2-1000-1000-1000-1001":{"person":null}"#,
            r#""S-1-5-80-1000-1000-1000-1001":{"person":null}"#,
            r#""S-1-5-32-545":{"person":null}"#,
        ] {
            assert_eq!(mit(alt, schlecht), Err(Ungueltig), "{schlecht}");
        }
    }

    #[test]
    fn stern_nur_hinter_schraegstrich() {
        // a rule of `regel_form` never ends in `*` without `/`; `passt` itself keeps such a rule exact
        assert!(!passt("/a*", "/ab"));
        assert!(passt("/a*", "/a*"));
    }

    #[test]
    fn kennt_nur_die_ziele_der_datei() {
        let r = Regeln::aus(
            &BTreeMap::from([("a.example".to_owned(), vec!["GET /*".to_owned()])]),
            &[],
        );
        assert!(r.kennt("a.example"));
        assert!(!r.kennt("b.example"));
    }

    #[test]
    fn groesse_an_der_grenze() {
        let gepolstert = |n: usize| format!("{GUT}{}", " ".repeat(n - GUT.len()));
        assert!(matches!(
            lesen(gepolstert(GROESSE_MAX).as_bytes(), EIGEN, aufloesen),
            Ok(Gelesen::Dienst(_))
        ));
        assert_eq!(
            lesen(gepolstert(GROESSE_MAX + 1).as_bytes(), EIGEN, aufloesen),
            Err(Ungueltig)
        );
    }

    #[test]
    fn startform_nur_wenn_alle_fuenf_leer() {
        // each object alone not empty: no start form; without `rollen.bruecke` a breach
        for (k, w) in [
            (
                "konten",
                r#"{"S-1-5-21-1000-1000-1000-1001":{"person":null}}"#,
            ),
            ("rollen", r#"{"hub":"x"}"#),
            ("ziele", r#"{"a.example":{"pfade":["GET /*"]}}"#),
            ("server", r#"{"x":{}}"#),
            ("kids", r#"{"x":{}}"#),
        ] {
            let leer = r#"{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}"#;
            let eins = leer.replacen(&format!(r#""{k}":{{}}"#), &format!(r#""{k}":{w}"#), 1);
            assert_ne!(eins, leer, "{k}");
            assert_eq!(
                lesen(eins.as_bytes(), EIGEN, aufloesen),
                Err(Ungueltig),
                "{k}"
            );
        }
        // accounts and the role without a target: the service, not the start form
        let ohne_ziele = GUT.replacen(
            &GUT[GUT.find(r#""ziele":"#).expect("ziele")
                ..GUT.find(r#","server""#).expect("server")],
            r#""ziele":{}"#,
            1,
        );
        assert!(matches!(
            lesen(ohne_ziele.as_bytes(), EIGEN, aufloesen),
            Ok(Gelesen::Dienst(r)) if r.ziele.is_empty() && r.konten.len() == 1
        ));
    }
}

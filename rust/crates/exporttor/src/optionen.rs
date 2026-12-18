//! The options of the gate: the effective values of the keys of the catalogue (contract, section 5), read from one strict
//! JSON file and checked in full. A missing key means its default; a key that the contract does not know, a wrong form or a
//! list with a double entry is `et.vorgabe_ungueltig`, never "off".

use std::collections::BTreeMap;

use regex::Regex;
use serde_json::Value;

use crate::code::Code;
use crate::form::{objekt, ohne_steuerzeichen, zweig_option_gueltig, zweigmuster_gueltig};
use crate::fund::Art;
use crate::json;
use crate::text::{literal_bytes, skelettform, vergleichsform};
use crate::zielrepo::eintrag_gueltig;

/// The rule of a project key (`push_tor.projekte`, the values of `push_tor.repo_projekte`), public so that a writer of the
/// options file judges a project by the same rule as this reader and has no second one.
pub use crate::form::schluessel_gueltig;

/// The branch model `gitflow`.
pub const GITFLOW: [&str; 5] = ["main", "develop", "feature/*", "release/*", "hotfix/*"];

/// One entry of the block list.
#[derive(Debug, Clone)]
pub struct SperrEintrag {
    /// Name, host or customer.
    pub art: Art,
    /// The value, as the admin wrote it. It never reaches an output.
    pub wert: String,
    /// The value in the compared form (contract 9.4), for the search in text.
    pub gefaltet: String,
    /// The value in the skeleton form (NFD without non-spacing marks, N1), for the second search in text.
    pub skelett: String,
    /// The value as bytes in ASCII lower case, for the search in a file that is no UTF-8.
    pub klein: Vec<u8>,
    /// The literal search of `klein`.
    pub suche: regex::bytes::Regex,
}

/// One allowed identity: patterns for the name and the address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentitaetMuster {
    /// Pattern for the name; `*` stands for any number of characters.
    pub name: String,
    /// Pattern for the address.
    pub mail: String,
}

/// The settings of one project (key `push_tor.projekte`).
#[derive(Debug, Clone)]
pub struct Projekt {
    /// The patterns of the branch model; `None` is off.
    pub branchmodell: Option<Vec<String>>,
    /// The ticket pattern; `None` is off.
    pub ticket: Option<Regex>,
}

/// The effective options.
#[derive(Debug, Clone)]
pub struct Optionen {
    /// Target repositories in normal form; empty: the gate does not act.
    pub zielrepos: Vec<String>,
    /// Locked branches; `@hauptzweig` stands for the branch HEAD of the remote points to.
    pub gesperrte_zweige: Vec<String>,
    /// Branch model and ticket pattern per project.
    pub projekte: BTreeMap<String, Projekt>,
    /// Remote in normal form to project, for the hook without a session.
    pub repo_projekte: BTreeMap<String, String>,
    /// The block list.
    pub sperrliste: Vec<SperrEintrag>,
    /// The allowed identities; empty: the check is off.
    pub identitaeten: Vec<IdentitaetMuster>,
    /// The forbidden trailer names; empty: the check is off.
    pub trailer_verboten: Vec<String>,
}

impl Default for Optionen {
    /// Every key at its default: no target repository, the main branch locked, nothing else.
    fn default() -> Self {
        Self {
            zielrepos: Vec::new(),
            gesperrte_zweige: vec!["@hauptzweig".to_owned()],
            projekte: BTreeMap::new(),
            repo_projekte: BTreeMap::new(),
            sperrliste: Vec::new(),
            identitaeten: Vec::new(),
            trailer_verboten: Vec::new(),
        }
    }
}

type Ergebnis<T> = Result<T, Code>;

fn liste(wert: &Value, hoechstens: usize) -> Ergebnis<&Vec<Value>> {
    let l = wert.as_array().ok_or(Code::VorgabeUngueltig)?;
    if l.len() > hoechstens {
        return Err(Code::VorgabeUngueltig);
    }
    Ok(l)
}

fn zeichen(s: &str) -> usize {
    s.chars().count()
}

fn texte(l: &[Value], gut: impl Fn(&str) -> bool) -> Ergebnis<Vec<&str>> {
    l.iter()
        .map(|w| w.as_str().filter(|s| gut(s)).ok_or(Code::VorgabeUngueltig))
        .collect()
}

/// True when two entries are equal after ASCII lower case.
fn doppel_klein(l: &[&str]) -> bool {
    let mut k: Vec<String> = l.iter().map(|s| s.to_ascii_lowercase()).collect();
    k.sort_unstable();
    k.windows(2).any(|p| p[0] == p[1])
}

fn doppel<T: Ord>(l: &[T]) -> bool {
    let mut k: Vec<&T> = l.iter().collect();
    k.sort_unstable();
    k.windows(2).any(|p| p[0] == p[1])
}

fn zielrepos(wert: &Value) -> Ergebnis<Vec<String>> {
    let eintraege = texte(liste(wert, 64)?, eintrag_gueltig)?;
    if doppel_klein(&eintraege) {
        return Err(Code::VorgabeUngueltig);
    }
    Ok(eintraege.into_iter().map(str::to_owned).collect())
}

fn gesperrte_zweige(wert: &Value) -> Ergebnis<Vec<String>> {
    let eintraege = texte(liste(wert, 64)?, |s| {
        s == "@hauptzweig" || zweig_option_gueltig(s)
    })?;
    if doppel(&eintraege) {
        return Err(Code::VorgabeUngueltig);
    }
    Ok(eintraege.into_iter().map(str::to_owned).collect())
}

fn projekt(wert: &Value) -> Ergebnis<Projekt> {
    let o = objekt(wert, &[], &["branchmodell", "ticket"]).ok_or(Code::VorgabeUngueltig)?;
    let branchmodell = match o.get("branchmodell") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s == "gitflow" => {
            Some(GITFLOW.iter().map(|m| (*m).to_owned()).collect())
        }
        Some(w) => {
            let m = objekt(w, &["muster"], &[]).ok_or(Code::VorgabeUngueltig)?;
            let l = liste(&m["muster"], 64)?;
            if l.is_empty() {
                return Err(Code::VorgabeUngueltig);
            }
            let muster = texte(l, zweigmuster_gueltig)?;
            if doppel(&muster) {
                return Err(Code::VorgabeUngueltig);
            }
            Some(muster.into_iter().map(str::to_owned).collect())
        }
    };
    let ticket = match o.get("ticket") {
        None | Some(Value::Null) => None,
        Some(w) => {
            let m = objekt(w, &["muster"], &[]).ok_or(Code::VorgabeUngueltig)?;
            let s = m["muster"].as_str().ok_or(Code::VorgabeUngueltig)?;
            if s.is_empty() || s.len() > 256 || !s.bytes().all(|c| (0x20..=0x7e).contains(&c)) {
                return Err(Code::VorgabeUngueltig);
            }
            Some(Regex::new(s).map_err(|_| Code::VorgabeUngueltig)?)
        }
    };
    Ok(Projekt {
        branchmodell,
        ticket,
    })
}

fn repo_projekte(wert: &Value) -> Ergebnis<BTreeMap<String, String>> {
    let o = wert.as_object().ok_or(Code::VorgabeUngueltig)?;
    if o.len() > 256 {
        return Err(Code::VorgabeUngueltig);
    }
    let schluessel: Vec<&str> = o.keys().map(String::as_str).collect();
    if !schluessel.iter().all(|k| eintrag_gueltig(k)) || doppel_klein(&schluessel) {
        return Err(Code::VorgabeUngueltig);
    }
    o.iter()
        .map(|(k, v)| {
            let p = v
                .as_str()
                .filter(|p| schluessel_gueltig(p))
                .ok_or(Code::VorgabeUngueltig)?;
            Ok((k.clone(), p.to_owned()))
        })
        .collect()
}

fn sperrliste(wert: &Value) -> Ergebnis<Vec<SperrEintrag>> {
    let l = liste(wert, 1024)?;
    let mut aus = Vec::with_capacity(l.len());
    for w in l {
        let o = objekt(w, &["art", "wert"], &[]).ok_or(Code::VorgabeUngueltig)?;
        let art = match o["art"].as_str() {
            Some("name") => Art::Name,
            Some("host") => Art::Host,
            Some("kunde") => Art::Kunde,
            _ => return Err(Code::VorgabeUngueltig),
        };
        let wert = o["wert"].as_str().ok_or(Code::VorgabeUngueltig)?;
        if zeichen(wert) < 3 || wert.len() > 256 || !ohne_steuerzeichen(wert) {
            return Err(Code::VorgabeUngueltig);
        }
        aus.push(SperrEintrag {
            art,
            wert: wert.to_owned(),
            gefaltet: vergleichsform(wert).text,
            skelett: skelettform(wert).text,
            klein: wert.to_ascii_lowercase().into_bytes(),
            suche: literal_bytes(wert.to_ascii_lowercase().as_bytes()),
        });
    }
    // The order of the loader: by the text of the kind, then by the value, byte for byte. The index of a finding counts in it.
    aus.sort_unstable_by(|a, b| {
        (a.art.text(), a.wert.as_str()).cmp(&(b.art.text(), b.wert.as_str()))
    });
    if aus
        .windows(2)
        .any(|p| p[0].art == p[1].art && p[0].wert == p[1].wert)
    {
        return Err(Code::VorgabeUngueltig);
    }
    Ok(aus)
}

fn muster_identitaet(s: &str) -> bool {
    (1..=256).contains(&zeichen(s))
        && !s
            .chars()
            .any(|c| crate::form::ist_steuerzeichen(c) || c == '<' || c == '>')
}

fn identitaeten(wert: &Value) -> Ergebnis<Vec<IdentitaetMuster>> {
    let l = liste(wert, 256)?;
    let mut aus = Vec::with_capacity(l.len());
    for w in l {
        let o = objekt(w, &["name", "mail"], &[]).ok_or(Code::VorgabeUngueltig)?;
        let feld = |k: &str| {
            o[k].as_str()
                .filter(|s| muster_identitaet(s))
                .ok_or(Code::VorgabeUngueltig)
        };
        aus.push(IdentitaetMuster {
            name: feld("name")?.to_owned(),
            mail: feld("mail")?.to_owned(),
        });
    }
    let mut paare: Vec<(&str, &str)> = aus
        .iter()
        .map(|e| (e.name.as_str(), e.mail.as_str()))
        .collect();
    paare.sort_unstable();
    if paare.windows(2).any(|p| p[0] == p[1]) {
        return Err(Code::VorgabeUngueltig);
    }
    Ok(aus)
}

fn trailer_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b[0].is_ascii_alphabetic()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
}

fn trailer_verboten(wert: &Value) -> Ergebnis<Vec<String>> {
    let namen = texte(liste(wert, 64)?, trailer_name)?;
    if doppel_klein(&namen) {
        return Err(Code::VorgabeUngueltig);
    }
    // The order of the loader: byte for byte. The index of a finding counts in it.
    let mut aus: Vec<String> = namen.into_iter().map(str::to_owned).collect();
    aus.sort_unstable();
    Ok(aus)
}

impl Optionen {
    /// Reads the options file: one strict JSON object with the blocks `push_tor` and `export_tor`, both optional.
    ///
    /// # Errors
    /// `et.vorgabe_ungueltig` for bad JSON, a duplicate key, a key outside the contract, a wrong form or a double entry.
    pub fn laden(roh: &[u8]) -> Result<Self, Code> {
        let wert = json::lesen(roh).map_err(|_| Code::VorgabeUngueltig)?;
        let wurzel =
            objekt(&wert, &[], &["push_tor", "export_tor"]).ok_or(Code::VorgabeUngueltig)?;
        let mut aus = Self::default();
        if let Some(w) = wurzel.get("push_tor") {
            let o = objekt(
                w,
                &[],
                &["zielrepos", "gesperrte_zweige", "projekte", "repo_projekte"],
            )
            .ok_or(Code::VorgabeUngueltig)?;
            if let Some(w) = o.get("zielrepos") {
                aus.zielrepos = zielrepos(w)?;
            }
            if let Some(w) = o.get("gesperrte_zweige") {
                aus.gesperrte_zweige = gesperrte_zweige(w)?;
            }
            if let Some(w) = o.get("projekte") {
                let p = w.as_object().ok_or(Code::VorgabeUngueltig)?;
                if p.len() > 256 || !p.keys().all(|k| schluessel_gueltig(k)) {
                    return Err(Code::VorgabeUngueltig);
                }
                for (k, v) in p {
                    aus.projekte.insert(k.clone(), projekt(v)?);
                }
            }
            if let Some(w) = o.get("repo_projekte") {
                aus.repo_projekte = repo_projekte(w)?;
            }
        }
        if let Some(w) = wurzel.get("export_tor") {
            let o = objekt(w, &[], &["sperrliste", "identitaeten", "trailer_verboten"])
                .ok_or(Code::VorgabeUngueltig)?;
            if let Some(w) = o.get("sperrliste") {
                aus.sperrliste = sperrliste(w)?;
            }
            if let Some(w) = o.get("identitaeten") {
                aus.identitaeten = identitaeten(w)?;
            }
            if let Some(w) = o.get("trailer_verboten") {
                aus.trailer_verboten = trailer_verboten(w)?;
            }
        }
        Ok(aus)
    }
}

impl Projekt {
    /// True when `zweig` fits the branch model; always true without one. A pattern `<prefix>/*` fits every branch that starts
    /// with `<prefix>/` and has at least one more character; every other pattern fits only itself, byte for byte.
    #[must_use]
    pub fn zweig_passt(&self, zweig: &str) -> bool {
        self.branchmodell.as_ref().is_none_or(|muster| {
            muster.iter().any(|m| match m.strip_suffix('*') {
                Some(vorn) if vorn.ends_with('/') => {
                    zweig.len() > vorn.len() && zweig.starts_with(vorn)
                }
                _ => m == zweig,
            })
        })
    }

    /// True when every message starts with the ticket pattern; always true without one.
    #[must_use]
    pub fn ticket_passt(&self, nachricht: &str) -> bool {
        self.ticket
            .as_ref()
            .is_none_or(|re| re.find(nachricht).is_some_and(|m| m.start() == 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn laden(w: &Value) -> Result<Optionen, Code> {
        Optionen::laden(w.to_string().as_bytes())
    }

    fn ungueltig(w: &Value) {
        assert_eq!(laden(w).map(|_| ()), Err(Code::VorgabeUngueltig), "{w}");
    }

    fn push_tor(k: &str, w: Value) -> Value {
        let mut inner = serde_json::Map::new();
        inner.insert(k.to_owned(), w);
        json!({"push_tor": inner})
    }

    fn export_tor(k: &str, w: Value) -> Value {
        let mut inner = serde_json::Map::new();
        inner.insert(k.to_owned(), w);
        json!({"export_tor": inner})
    }

    #[test]
    fn vorgaben() {
        let o = laden(&json!({})).expect("valid");
        assert_eq!(o.zielrepos.len(), 0);
        assert_eq!(o.gesperrte_zweige, ["@hauptzweig"]);
        assert!(o.projekte.is_empty() && o.repo_projekte.is_empty());
        assert!(
            o.sperrliste.is_empty() && o.identitaeten.is_empty() && o.trailer_verboten.is_empty()
        );
        let o = laden(&json!({"push_tor": {}, "export_tor": {}})).expect("valid");
        assert_eq!(o.gesperrte_zweige, ["@hauptzweig"]);
        let d = Optionen::default();
        assert_eq!(d.gesperrte_zweige, ["@hauptzweig"]);
    }

    #[test]
    fn unlesbar_und_unbekannt() {
        for roh in [
            &b""[..],
            b"{",
            b"[]",
            b"\xff",
            b"{\"push_tor\":{},\"push_tor\":{}}",
            b"{} x",
        ] {
            assert_eq!(
                Optionen::laden(roh).map(|_| ()),
                Err(Code::VorgabeUngueltig)
            );
        }
        ungueltig(&json!({"anderes": {}}));
        ungueltig(&json!({"push_tor": []}));
        ungueltig(&json!({"export_tor": null}));
        ungueltig(&json!({"push_tor": {"zielrepo": []}}));
        ungueltig(&json!({"export_tor": {"entwurf_sperrt": false}}));
        ungueltig(&json!({"export_tor": {"trailer": []}}));
    }

    #[test]
    fn zielrepos_form_und_doppel() {
        let o = laden(&push_tor(
            "zielrepos",
            json!([
                "git.example.invalid/team/produkt",
                "git.beispiel.example/a/b.c-d_e"
            ]),
        ))
        .expect("valid");
        assert_eq!(
            o.zielrepos,
            [
                "git.example.invalid/team/produkt",
                "git.beispiel.example/a/b.c-d_e"
            ]
        );
        assert_eq!(
            laden(&push_tor("zielrepos", json!([])))
                .expect("valid")
                .zielrepos
                .len(),
            0
        );
        for eintrag in [
            "https://git.example.invalid/team/produkt.git",
            "git.example.invalid/team/produkt.git",
            "Git.example.invalid/team/produkt",
            "192.0.2.10/team/produkt",
            "git@git.example.invalid/team/produkt",
            "git.example.invalid:22/team/produkt",
            "git.example.invalid",
            "git.example.invalid/team/../produkt",
        ] {
            ungueltig(&push_tor("zielrepos", json!([eintrag])));
        }
        ungueltig(&push_tor("zielrepos", json!([5])));
        ungueltig(&push_tor("zielrepos", json!("x")));
        ungueltig(&push_tor(
            "zielrepos",
            json!([
                "git.example.invalid/team/produkt",
                "git.example.invalid/team/produkt"
            ]),
        ));
        ungueltig(&push_tor(
            "zielrepos",
            json!([
                "git.example.invalid/team/produkt",
                "git.example.invalid/Team/Produkt"
            ]),
        ));
        let viele: Vec<String> = (0..64)
            .map(|i| format!("git.example.invalid/team/p{i}"))
            .collect();
        assert_eq!(
            laden(&push_tor("zielrepos", json!(viele)))
                .expect("valid")
                .zielrepos
                .len(),
            64
        );
        let zu_viele: Vec<String> = (0..65)
            .map(|i| format!("git.example.invalid/team/p{i}"))
            .collect();
        ungueltig(&push_tor("zielrepos", json!(zu_viele)));
    }

    #[test]
    fn gesperrte_zweige_form() {
        let o = laden(&push_tor(
            "gesperrte_zweige",
            json!(["@hauptzweig", "release", "a/b"]),
        ))
        .expect("valid");
        assert_eq!(o.gesperrte_zweige, ["@hauptzweig", "release", "a/b"]);
        assert_eq!(
            laden(&push_tor("gesperrte_zweige", json!([])))
                .expect("valid")
                .gesperrte_zweige
                .len(),
            0
        );
        for eintrag in [
            "refs/heads/main",
            "release..1",
            "@HAUPTZWEIG",
            "@anderes",
            "",
            "a//b",
            "/a",
            "x.lock",
        ] {
            ungueltig(&push_tor("gesperrte_zweige", json!([eintrag])));
        }
        ungueltig(&push_tor("gesperrte_zweige", json!(["main", "main"])));
        ungueltig(&push_tor(
            "gesperrte_zweige",
            json!(["@hauptzweig", "@hauptzweig"]),
        ));
        assert!(laden(&push_tor("gesperrte_zweige", json!(["main", "Main"]))).is_ok());
        let viele: Vec<String> = (0..64).map(|i| format!("z{i}")).collect();
        assert!(laden(&push_tor("gesperrte_zweige", json!(viele))).is_ok());
        let zu_viele: Vec<String> = (0..65).map(|i| format!("z{i}")).collect();
        ungueltig(&push_tor("gesperrte_zweige", json!(zu_viele)));
    }

    #[test]
    fn projekte() {
        let w = push_tor(
            "projekte",
            json!({"p1": {"branchmodell": "gitflow", "ticket": {"muster": "[A-Z][A-Z0-9]+-[0-9]+ "}},
                   "p2": {"branchmodell": {"muster": ["develop", "feature/*"]}, "ticket": null},
                   "p3": {}, "p4": {"branchmodell": null}}),
        );
        let o = laden(&w).expect("valid");
        assert_eq!(o.projekte.len(), 4);
        assert_eq!(
            o.projekte["p1"].branchmodell.as_deref(),
            Some(&GITFLOW.map(String::from)[..])
        );
        assert!(o.projekte["p1"].ticket.is_some());
        assert_eq!(
            o.projekte["p2"].branchmodell.as_deref(),
            Some(&["develop".to_owned(), "feature/*".to_owned()][..])
        );
        assert!(o.projekte["p2"].ticket.is_none());
        assert!(o.projekte["p3"].branchmodell.is_none() && o.projekte["p3"].ticket.is_none());
        for bad in [
            json!({"P1": {}}),
            json!({"p1": {"branchmodell": "trunk"}}),
            json!({"p1": {"branchmodell": {"muster": []}}}),
            json!({"p1": {"branchmodell": {"muster": ["feature/*/x"]}}}),
            json!({"p1": {"branchmodell": {"muster": ["a", "a"]}}}),
            json!({"p1": {"branchmodell": {"muster": "a"}}}),
            json!({"p1": {"branchmodell": {}}}),
            json!({"p1": {"branchmodell": {"muster": ["a"], "x": 1}}}),
            json!({"p1": {"branchmodell": 5}}),
            json!({"p1": {"ticket": {"muster": ""}}}),
            json!({"p1": {"ticket": {"muster": "[A-"}}}),
            json!({"p1": {"ticket": {"muster": "ä"}}}),
            json!({"p1": {"ticket": {"muster": "a\tb"}}}),
            json!({"p1": {"ticket": {"muster": 5}}}),
            json!({"p1": {"ticket": {}}}),
            json!({"p1": {"ticket": "x"}}),
            json!({"p1": {"anderes": null}}),
            json!({"p1": []}),
            json!([]),
        ] {
            ungueltig(&push_tor("projekte", bad));
        }
        let viele: serde_json::Map<String, Value> =
            (0..256).map(|i| (format!("p{i}"), json!({}))).collect();
        assert_eq!(
            laden(&push_tor("projekte", Value::Object(viele)))
                .expect("valid")
                .projekte
                .len(),
            256
        );
        let zu_viele: serde_json::Map<String, Value> =
            (0..257).map(|i| (format!("p{i}"), json!({}))).collect();
        ungueltig(&push_tor("projekte", Value::Object(zu_viele)));
        let muster: Vec<String> = (0..64).map(|i| format!("z{i}")).collect();
        assert!(
            laden(&push_tor(
                "projekte",
                json!({"p": {"branchmodell": {"muster": muster}}})
            ))
            .is_ok()
        );
        let muster: Vec<String> = (0..65).map(|i| format!("z{i}")).collect();
        ungueltig(&push_tor(
            "projekte",
            json!({"p": {"branchmodell": {"muster": muster}}}),
        ));
        assert!(
            laden(&push_tor(
                "projekte",
                json!({"p": {"ticket": {"muster": "a".repeat(256)}}})
            ))
            .is_ok()
        );
        ungueltig(&push_tor(
            "projekte",
            json!({"p": {"ticket": {"muster": "a".repeat(257)}}}),
        ));
    }

    #[test]
    fn muster_ohne_schraegstrich_vor_dem_stern_passt_nur_sich_selbst() {
        // The loader refuses such a pattern; the method must still not read it as a prefix.
        let p = Projekt {
            branchmodell: Some(vec!["feature*".to_owned()]),
            ticket: None,
        };
        assert!(p.zweig_passt("feature*"));
        assert!(!p.zweig_passt("featurex"));
        assert!(!p.zweig_passt("feature/x"));
    }

    #[test]
    fn branchmodell_und_ticket_wirken() {
        let o = laden(&push_tor(
            "projekte",
            json!({"p1": {"branchmodell": "gitflow", "ticket": {"muster": "[A-Z][A-Z0-9]+-[0-9]+ "}},
                   "p3": {"branchmodell": {"muster": ["develop", "feature/*"]}}, "p5": {}}),
        ))
        .expect("valid");
        let p1 = &o.projekte["p1"];
        for z in ["main", "develop", "feature/x", "release/1", "hotfix/a/b"] {
            assert!(p1.zweig_passt(z), "{z}");
        }
        for z in [
            "meinzweig",
            "feature",
            "feature/",
            "Main",
            "mainx",
            "release",
            "xfeature/x",
        ] {
            assert!(!p1.zweig_passt(z), "{z}");
        }
        let p3 = &o.projekte["p3"];
        assert!(
            p3.zweig_passt("develop")
                && p3.zweig_passt("feature/a")
                && p3.zweig_passt("feature/a/b")
        );
        assert!(
            !p3.zweig_passt("feature")
                && !p3.zweig_passt("developer")
                && !p3.zweig_passt("Feature/a")
        );
        assert!(!p3.zweig_passt("feature/"));
        assert!(
            o.projekte["p5"].zweig_passt("irgendwas") && o.projekte["p5"].ticket_passt("irgendwas")
        );
        assert!(p1.ticket_passt("PRJ-1 Text"));
        assert!(p1.ticket_passt("AB-12 x\n\nmehr"));
        assert!(!p1.ticket_passt("Ohne"));
        assert!(!p1.ticket_passt(" PRJ-1 Text"));
        assert!(!p1.ticket_passt("Text PRJ-1 mehr"));
        assert!(!p1.ticket_passt("PRJ-1"));
        assert!(!p1.ticket_passt(""));
    }

    #[test]
    fn repo_projekte_form() {
        let o = laden(&push_tor(
            "repo_projekte",
            json!({"git.example.invalid/team/produkt": "p1"}),
        ))
        .expect("valid");
        assert_eq!(o.repo_projekte["git.example.invalid/team/produkt"], "p1");
        assert!(
            laden(&push_tor("repo_projekte", json!({})))
                .expect("valid")
                .repo_projekte
                .is_empty()
        );
        for bad in [
            json!({"git.example.invalid/team/produkt.git": "p1"}),
            json!({"https://git.example.invalid/team/produkt.git": "p1"}),
            json!({"git.example.invalid/team/produkt": null}),
            json!({"git.example.invalid/team/produkt": "P1"}),
            json!({"git.example.invalid/team/produkt": 5}),
            json!({"git.example.invalid/team/produkt": "p1", "git.example.invalid/Team/Produkt": "p2"}),
            json!([]),
        ] {
            ungueltig(&push_tor("repo_projekte", bad));
        }
        let viele: serde_json::Map<String, Value> = (0..256)
            .map(|i| (format!("git.example.invalid/team/p{i}"), json!("p1")))
            .collect();
        assert_eq!(
            laden(&push_tor("repo_projekte", Value::Object(viele)))
                .expect("valid")
                .repo_projekte
                .len(),
            256
        );
        let zu_viele: serde_json::Map<String, Value> = (0..257)
            .map(|i| (format!("git.example.invalid/team/p{i}"), json!("p1")))
            .collect();
        ungueltig(&push_tor("repo_projekte", Value::Object(zu_viele)));
    }

    #[test]
    fn sperrliste_form() {
        let w = export_tor(
            "sperrliste",
            json!([{"art": "name", "wert": "Erika Beispiel"}, {"art": "host", "wert": "intern.beispiel.invalid"}, {"art": "kunde", "wert": "Ärger"}]),
        );
        let o = laden(&w).expect("valid");
        assert_eq!(o.sperrliste.len(), 3);
        // Sorted by the text of the kind (host, kunde, name), not in the order of the file.
        assert_eq!(
            (
                o.sperrliste[0].art,
                o.sperrliste[1].art,
                o.sperrliste[2].art
            ),
            (Art::Host, Art::Kunde, Art::Name)
        );
        assert_eq!(o.sperrliste[2].wert, "Erika Beispiel");
        assert_eq!(o.sperrliste[2].gefaltet, "erika beispiel");
        assert_eq!(o.sperrliste[2].klein, b"erika beispiel");
        assert_eq!(o.sperrliste[1].gefaltet, "ärger");
        assert!(
            laden(&export_tor("sperrliste", json!([])))
                .expect("valid")
                .sperrliste
                .is_empty()
        );
        assert!(
            laden(&export_tor(
                "sperrliste",
                json!([{"art": "name", "wert": "Ada"}])
            ))
            .is_ok()
        );
        assert!(
            laden(&export_tor(
                "sperrliste",
                json!([{"art": "name", "wert": "äöü"}])
            ))
            .is_ok()
        );
        for bad in [
            json!([{"art": "name", "wert": "ab"}]),
            json!([{"art": "name", "wert": "äö"}]),
            json!([{"art": "name", "wert": ""}]),
            json!([{"art": "ort", "wert": "Beispielstadt"}]),
            json!([{"art": "name", "wert": "Erika\tBeispiel"}]),
            json!([{"art": "name", "wert": "Erika\u{7f}Beispiel"}]),
            json!([{"art": "name", "wert": "b".repeat(257)}]),
            json!([{"art": "name", "wert": 5}]),
            json!([{"art": "name"}]),
            json!([{"wert": "Erika Beispiel"}]),
            json!([{"art": "name", "wert": "Erika Beispiel", "x": 1}]),
            json!([{"art": "name", "wert": "Erika Beispiel"}, {"art": "name", "wert": "Erika Beispiel"}]),
            json!(["Erika Beispiel"]),
            json!({}),
        ] {
            ungueltig(&export_tor("sperrliste", bad));
        }
        assert!(
            laden(&export_tor(
                "sperrliste",
                json!([{"art": "name", "wert": "b".repeat(256)}])
            ))
            .is_ok()
        );
        assert!(laden(&export_tor("sperrliste", json!([{"art": "name", "wert": "Erika Beispiel"}, {"art": "host", "wert": "Erika Beispiel"}]))).is_ok());
        assert!(laden(&export_tor("sperrliste", json!([{"art": "name", "wert": "Erika Beispiel"}, {"art": "name", "wert": "erika beispiel"}]))).is_ok());
        let viele: Vec<Value> = (0..1024)
            .map(|i| json!({"art": "name", "wert": format!("Name {i}")}))
            .collect();
        assert_eq!(
            laden(&export_tor("sperrliste", json!(viele)))
                .expect("valid")
                .sperrliste
                .len(),
            1024
        );
        let zu_viele: Vec<Value> = (0..1025)
            .map(|i| json!({"art": "name", "wert": format!("Name {i}")}))
            .collect();
        ungueltig(&export_tor("sperrliste", json!(zu_viele)));
    }

    #[test]
    fn sperrliste_wird_nach_art_und_wert_sortiert() {
        let w = export_tor(
            "sperrliste",
            json!([
                {"art": "name", "wert": "Zora Beispiel"}, {"art": "name", "wert": "Anna Beispiel"},
                {"art": "host", "wert": "beta.beispiel.invalid"}, {"art": "host", "wert": "alpha.beispiel.invalid"},
                {"art": "kunde", "wert": "Beispielkunde"}, {"art": "name", "wert": "anna zweite"}
            ]),
        );
        let o = laden(&w).expect("valid");
        assert_eq!(
            o.sperrliste.iter().map(|e| e.art).collect::<Vec<_>>(),
            [
                Art::Host,
                Art::Host,
                Art::Kunde,
                Art::Name,
                Art::Name,
                Art::Name
            ]
        );
        assert_eq!(
            o.sperrliste
                .iter()
                .map(|e| e.wert.as_str())
                .collect::<Vec<_>>(),
            [
                "alpha.beispiel.invalid",
                "beta.beispiel.invalid",
                "Beispielkunde",
                "Anna Beispiel",
                "Zora Beispiel",
                "anna zweite"
            ]
        );
        // Doubles are found after sorting, also when they are not neighbours in the file.
        ungueltig(&export_tor(
            "sperrliste",
            json!([{"art": "name", "wert": "Ada Beispiel"}, {"art": "host", "wert": "x.beispiel.invalid"}, {"art": "name", "wert": "Ada Beispiel"}]),
        ));
    }

    #[test]
    fn identitaeten_form() {
        let w = export_tor(
            "identitaeten",
            json!([{"name": "Mira Muster", "mail": "mira.muster@example.invalid"}, {"name": "Team *", "mail": "team.*@example.invalid"}]),
        );
        let o = laden(&w).expect("valid");
        assert_eq!(o.identitaeten.len(), 2);
        assert_eq!(
            o.identitaeten[1],
            IdentitaetMuster {
                name: "Team *".to_owned(),
                mail: "team.*@example.invalid".to_owned()
            }
        );
        assert_eq!(
            laden(&export_tor("identitaeten", json!([])))
                .expect("valid")
                .identitaeten
                .len(),
            0
        );
        for bad in [
            json!([{"name": "", "mail": "a"}]),
            json!([{"name": "a", "mail": ""}]),
            json!([{"name": "a"}]),
            json!([{"mail": "a"}]),
            json!([{"name": "Mira Muster", "mail": "mira@example.invalid", "rolle": "admin"}]),
            json!([{"name": "Mira\tMuster", "mail": "a"}]),
            json!([{"name": "a", "mail": "<mira@example.invalid>"}]),
            json!([{"name": "a>b", "mail": "a"}]),
            json!([{"name": "n".repeat(257), "mail": "a"}]),
            json!([{"name": "a", "mail": "n".repeat(257)}]),
            json!([{"name": 5, "mail": "a"}]),
            json!([{"name": "a", "mail": "a"}, {"name": "a", "mail": "a"}]),
            json!({}),
        ] {
            ungueltig(&export_tor("identitaeten", bad));
        }
        assert!(
            laden(&export_tor(
                "identitaeten",
                json!([{"name": "n".repeat(256), "mail": "m".repeat(256)}])
            ))
            .is_ok()
        );
        assert!(
            laden(&export_tor(
                "identitaeten",
                json!([{"name": "ä".repeat(256), "mail": "*"}])
            ))
            .is_ok()
        );
        assert!(laden(&export_tor("identitaeten", json!([{"name": "a", "mail": "a"}, {"name": "a", "mail": "b"}, {"name": "b", "mail": "a"}]))).is_ok());
        let viele: Vec<Value> = (0..256)
            .map(|i| json!({"name": format!("Person {i}"), "mail": "*"}))
            .collect();
        assert_eq!(
            laden(&export_tor("identitaeten", json!(viele)))
                .expect("valid")
                .identitaeten
                .len(),
            256
        );
        let zu_viele: Vec<Value> = (0..257)
            .map(|i| json!({"name": format!("Person {i}"), "mail": "*"}))
            .collect();
        ungueltig(&export_tor("identitaeten", json!(zu_viele)));
    }

    #[test]
    fn trailer_namen() {
        let o = laden(&export_tor(
            "trailer_verboten",
            json!(["Co-authored-by", "Generated-by"]),
        ))
        .expect("valid");
        assert_eq!(o.trailer_verboten, ["Co-authored-by", "Generated-by"]);
        // Sorted byte for byte, capital letters first, not in the order of the file and not without ASCII case.
        let o = laden(&export_tor(
            "trailer_verboten",
            json!(["Signed-off-by", "generated-by", "Co-authored-by"]),
        ))
        .expect("valid");
        assert_eq!(
            o.trailer_verboten,
            ["Co-authored-by", "Signed-off-by", "generated-by"]
        );
        assert_eq!(
            laden(&export_tor("trailer_verboten", json!([])))
                .expect("valid")
                .trailer_verboten
                .len(),
            0
        );
        for bad in [
            json!([""]),
            json!(["Co-authored-by:"]),
            json!(["Co authored"]),
            json!(["1abc"]),
            json!(["-abc"]),
            json!(["äb"]),
            json!([5]),
            json!(["Co-authored-by", "Co-authored-by"]),
            json!(["Co-authored-by", "CO-AUTHORED-BY"]),
            json!("x"),
        ] {
            ungueltig(&export_tor("trailer_verboten", bad));
        }
        assert!(laden(&export_tor("trailer_verboten", json!(["a".repeat(64)]))).is_ok());
        ungueltig(&export_tor("trailer_verboten", json!(["a".repeat(65)])));
        let viele: Vec<String> = (0..64).map(|i| format!("Trailer-{i}")).collect();
        assert!(laden(&export_tor("trailer_verboten", json!(viele))).is_ok());
        let zu_viele: Vec<String> = (0..65).map(|i| format!("Trailer-{i}")).collect();
        ungueltig(&export_tor("trailer_verboten", json!(zu_viele)));
    }
}

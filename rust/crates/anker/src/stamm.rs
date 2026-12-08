//! The root file of the anchor (section 3.1): closed form, strict JSON, at most 1 MiB, read only from its fixed place.
//!
//! Form of the keys (proposal for OPEN 12 of the contract): `schluessel.bau` and `schluessel.anker` map a key id (`kid`)
//! to the Ed25519 public key, Base64 with padding (32 bytes). `geraete` maps a device id to
//! `{"person": "ps_<32 hex>", "schluessel": <Ed25519 public key, Base64>}`.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;

use crate::codes::Code;
use crate::json::{ist_hex, ist_hex64, lies_streng};
use crate::orte::{self, System};
use crate::rechte::{Konten, KontoArt, Rechte, root_eigen};

/// The largest root file in bytes.
pub const GRENZE: usize = 1 << 20;

/// A registered device (section 5.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geraet {
    /// The pseudonym of the person, `ps_<32 hex>`.
    pub person: String,
    /// The public key (`EdDSA`, Ed25519).
    pub schluessel: [u8; 32],
}

/// A valid root file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    missing_docs,
    reason = "the fields are named like the fields of section 3.1"
)]
pub struct Stamm {
    pub plattform: System,
    pub hauptzweig: String,
    pub anker_konto: String,
    pub orchestrator_konto: String,
    pub orchestrator_bestaetigt: bool,
    pub orchestrator_arten: Vec<String>,
    pub freigabe_arten: Vec<String>,
    pub schluessel_bau: BTreeMap<String, [u8; 32]>,
    pub schluessel_anker: BTreeMap<String, [u8; 32]>,
    pub geraete: BTreeMap<String, Geraet>,
    pub gesperrt: Vec<String>,
    pub wartefrist_ms: u64,
    pub schein_frist_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Roh {
    fassung: u64,
    plattform: String,
    hauptzweig: String,
    anker_konto: String,
    orchestrator_konto: String,
    orchestrator_bestaetigt: bool,
    orchestrator_arten: Vec<String>,
    freigabe_arten: Vec<String>,
    schluessel: RohSchluessel,
    geraete: BTreeMap<String, RohGeraet>,
    gesperrt: Vec<String>,
    wartefrist_ms: u64,
    schein_frist_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RohSchluessel {
    bau: BTreeMap<String, String>,
    anker: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RohGeraet {
    person: String,
    schluessel: String,
}

/// 32 bytes from Base64 with padding.
#[must_use]
pub fn schluessel_32(text: &str) -> Option<[u8; 32]> {
    STANDARD.decode(text).ok()?.try_into().ok()
}

fn schluesselliste(roh: BTreeMap<String, String>) -> Option<BTreeMap<String, [u8; 32]>> {
    roh.into_iter()
        .map(|(kid, s)| Some((kid, schluessel_32(&s)?)))
        .collect()
}

fn pseudonym_ok(text: &str) -> bool {
    text.strip_prefix("ps_")
        .is_some_and(|rest| ist_hex(rest, 32))
}

/// The root file from `bytes`, checked after section 3.1, or `anker.stamm_ungueltig`.
///
/// # Errors
/// `Code::StammUngueltig` for any break of the form or of an account rule.
pub fn lies(bytes: &[u8], konten: &dyn Konten) -> Result<Stamm, Code> {
    pruefe(bytes, konten).ok_or(Code::StammUngueltig)
}

fn pruefe(bytes: &[u8], konten: &dyn Konten) -> Option<Stamm> {
    if bytes.len() > GRENZE {
        return None;
    }
    let roh: Roh = serde_json::from_value(lies_streng(bytes)?).ok()?;
    if roh.fassung != 1 {
        return None;
    }
    let plattform = System::aus_text(&roh.plattform)?;
    let anker_frei = konten.art(&roh.anker_konto) == KontoArt::Andere;
    let orchestrator_frei = konten.art(&roh.orchestrator_konto) == KontoArt::Andere;
    if !anker_frei || !orchestrator_frei || roh.anker_konto == roh.orchestrator_konto {
        return None;
    }
    if !roh.gesperrt.iter().all(|g| ist_hex64(g)) {
        return None;
    }
    let mut geraete = BTreeMap::new();
    for (id, g) in roh.geraete {
        if !pseudonym_ok(&g.person) {
            return None;
        }
        let schluessel = schluessel_32(&g.schluessel)?;
        geraete.insert(
            id,
            Geraet {
                person: g.person,
                schluessel,
            },
        );
    }
    Some(Stamm {
        plattform,
        hauptzweig: roh.hauptzweig,
        anker_konto: roh.anker_konto,
        orchestrator_konto: roh.orchestrator_konto,
        orchestrator_bestaetigt: roh.orchestrator_bestaetigt,
        orchestrator_arten: roh.orchestrator_arten,
        freigabe_arten: roh.freigabe_arten,
        schluessel_bau: schluesselliste(roh.schluessel.bau)?,
        schluessel_anker: schluesselliste(roh.schluessel.anker)?,
        geraete,
        gesperrt: roh.gesperrt,
        wartefrist_ms: roh.wartefrist_ms,
        schein_frist_ms: roh.schein_frist_ms,
    })
}

/// What the core needs to read the root file: the kind of an account, the rights of a path, and the bytes of a file.
pub trait Ablage: Konten {
    /// The system the program runs on.
    fn system(&self) -> System;
    /// The measured rights of `pfad` (one of the fixed places of [`orte`]), or `None` if it does not exist.
    fn rechte(&self, pfad: &str) -> Option<Rechte>;
    /// The bytes of the file at `pfad`, at most `grenze + 1` of them, or `None` if it cannot be read.
    fn lies(&self, pfad: &str, grenze: usize) -> Option<Vec<u8>>;
}

/// The root file from its fixed place, after R-ROOT (`anker.stamm_rechte`) and then after its form
/// (`anker.stamm_ungueltig`). Steps 2 and 3 of the start, step A2 of the rollout.
///
/// # Errors
/// `Code::StammRechte` or `Code::StammUngueltig`.
pub fn laden(a: &dyn Ablage) -> Result<Stamm, Code> {
    let ort = orte::stamm(a.system());
    let rechte = a.rechte(ort).ok_or(Code::StammRechte)?;
    if !root_eigen(&rechte, a) {
        return Err(Code::StammRechte);
    }
    let bytes = a.lies(ort, GRENZE).ok_or(Code::StammUngueltig)?;
    lies(&bytes, a)
}

#[cfg(test)]
mod tests {
    use super::{GRENZE, Konten, lies, pseudonym_ok, schluessel_32};
    use crate::codes::Code;
    use crate::rechte::KontoArt;
    use serde_json::{Value, json};

    struct K;
    impl Konten for K {
        fn art(&self, name: &str) -> KontoArt {
            match name {
                "system" => KontoArt::Root,
                "person" => KontoArt::Person,
                _ => KontoArt::Andere,
            }
        }
    }

    const NULL32: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

    fn gut() -> Value {
        json!({
            "fassung": 1, "plattform": "linux", "hauptzweig": "main", "anker_konto": "anker",
            "orchestrator_konto": "orchestrator", "orchestrator_bestaetigt": true,
            "orchestrator_arten": ["a"], "freigabe_arten": ["a", "b"],
            "schluessel": {"bau": {"bau-1": NULL32}, "anker": {"anker-1": NULL32}},
            "geraete": {"g-1": {"person": format!("ps_{}", "0".repeat(32)), "schluessel": NULL32}},
            "gesperrt": ["0".repeat(64)], "wartefrist_ms": 0, "schein_frist_ms": 900_000
        })
    }

    fn mit(feld: &str, wert: Value) -> Vec<u8> {
        let mut v = gut();
        v[feld] = wert;
        serde_json::to_vec(&v).expect("json")
    }

    #[test]
    fn a_good_root_file_is_read() {
        let s = lies(&serde_json::to_vec(&gut()).expect("json"), &K).expect("valid");
        assert_eq!(s.geraete["g-1"].schluessel, [0; 32]);
        assert_eq!(s.schein_frist_ms, 900_000);
        assert_eq!(s.gesperrt.len(), 1);
    }

    #[test]
    fn breaks_of_the_form_are_refused() {
        let schlecht = [
            mit("fassung", json!(2)),
            mit("plattform", json!("bsd")),
            mit("anker_konto", json!("system")),
            mit("anker_konto", json!("person")),
            mit("orchestrator_konto", json!("person")),
            mit("orchestrator_konto", json!("anker")),
            mit("gesperrt", json!(["xyz"])),
            mit(
                "geraete",
                json!({"g": {"person": "ps_1", "schluessel": NULL32}}),
            ),
            mit(
                "geraete",
                json!({"g": {"person": format!("ps_{}", "0".repeat(32)), "schluessel": "AA=="}}),
            ),
            mit("schluessel", json!({"bau": {"b": "AA=="}, "anker": {}})),
            mit("schluessel", json!({"bau": {}, "anker": {"a": "AA=="}})),
            mit("extra", json!(1)),
            br#"{"fassung":1,"fassung":1}"#.to_vec(),
        ];
        for b in schlecht {
            assert_eq!(
                lies(&b, &K),
                Err(Code::StammUngueltig),
                "{}",
                String::from_utf8_lossy(&b)
            );
        }
    }

    #[test]
    fn size_limit() {
        let mut v = gut();
        let ohne = serde_json::to_vec(&v).expect("json").len();
        v["hauptzweig"] = json!("m".repeat(GRENZE - ohne + 4));
        let b = serde_json::to_vec(&v).expect("json");
        assert_eq!(b.len(), GRENZE);
        assert!(lies(&b, &K).is_ok());
        v["hauptzweig"] = json!("m".repeat(GRENZE - ohne + 5));
        assert_eq!(
            lies(&serde_json::to_vec(&v).expect("json"), &K),
            Err(Code::StammUngueltig)
        );
    }

    #[test]
    fn helpers() {
        assert!(pseudonym_ok(&format!("ps_{}", "a".repeat(32))));
        assert!(!pseudonym_ok(&format!("px_{}", "a".repeat(32))));
        assert_eq!(schluessel_32(NULL32), Some([0; 32]));
        assert_eq!(schluessel_32("AA=="), None);
        assert_eq!(
            schluessel_32("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
            None
        );
    }
}

//! The manifest (contract, section 5) and the plain text `manifest_laenge || manifest || daten`. Stage 4.

use serde_json::{Map, Value, json};

use crate::Code;
use crate::format::{gleich, hex_lesen, sha256_hex};
use crate::liste::{Art, Wurzel, ist_personenbezug};

/// One entry of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eintrag {
    /// Key of the positive list.
    pub wurzel: String,
    /// Account name or SID for rows `person.*`, else `None`.
    pub person: Option<String>,
    /// Path relative to the folder of the row.
    pub pfad: String,
    /// Kind.
    pub art: Art,
    /// Length of the file (0 for a folder).
    pub groesse: u64,
    /// sha256 of the file as hex (`None` for a folder).
    pub sha256: Option<String>,
}

impl Eintrag {
    /// The key of the order: row, person (`""` for none), path.
    #[must_use]
    pub fn schluessel(&self) -> (&str, &str, &str) {
        (
            &self.wurzel,
            self.person.as_deref().unwrap_or(""),
            &self.pfad,
        )
    }

    fn wert(&self) -> Value {
        let mut m = Map::new();
        m.insert("art".into(), json!(self.art.name()));
        if self.art != Art::Ordner {
            m.insert("groesse".into(), json!(self.groesse));
            m.insert(
                "sha256".into(),
                json!(self.sha256.clone().unwrap_or_default()),
            );
        }
        m.insert(
            "person".into(),
            self.person.clone().map_or(Value::Null, Value::String),
        );
        m.insert("pfad".into(), json!(self.pfad));
        m.insert("wurzel".into(), json!(self.wurzel));
        Value::Object(m)
    }
}

/// The manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// `linux` or `windows`.
    pub system: String,
    /// Milliseconds since 1970.
    pub erstellt_ms: u64,
    /// Name and version of the product.
    pub produkt: String,
    /// True when the backup holds personal data.
    pub personenbezug: bool,
    /// The entries in their order.
    pub eintraege: Vec<Eintrag>,
}

/// One file of the plain text with its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inhalt {
    /// The entry.
    pub eintrag: Eintrag,
    /// The bytes (empty for a folder).
    pub bytes: Vec<u8>,
}

impl Manifest {
    /// The canonical bytes (RFC 8785).
    ///
    /// # Errors
    /// [`Code::Intern`] when the canonical form fails.
    pub fn bytes(&self) -> Result<Vec<u8>, Code> {
        let wert = json!({
            "eintraege": self.eintraege.iter().map(Eintrag::wert).collect::<Vec<_>>(),
            "erstellt_ms": self.erstellt_ms,
            "fassung": 1,
            "personenbezug": self.personenbezug,
            "produkt": self.produkt,
            "system": self.system,
        });
        formate::kette::kanonisch(&wert)
            .map(String::into_bytes)
            .map_err(|_| Code::Intern)
    }
}

/// Builds the manifest and the plain text from the files, sorted after section 5.
///
/// # Errors
/// [`Code::Intern`] for a double key or a failing canonical form.
pub fn klartext_bauen(
    system: &str,
    produkt: &str,
    erstellt_ms: u64,
    mut dateien: Vec<Inhalt>,
) -> Result<(Manifest, Vec<u8>), Code> {
    dateien.sort_by(|a, b| a.eintrag.schluessel().cmp(&b.eintrag.schluessel()));
    if dateien
        .windows(2)
        .any(|p| p[0].eintrag.schluessel() == p[1].eintrag.schluessel())
    {
        return Err(Code::Intern);
    }
    let personenbezug = dateien
        .iter()
        .any(|d| ist_personenbezug(&d.eintrag.wurzel, &d.eintrag.pfad));
    let manifest = Manifest {
        system: system.into(),
        erstellt_ms,
        produkt: produkt.into(),
        personenbezug,
        eintraege: dateien.iter().map(|d| d.eintrag.clone()).collect(),
    };
    let m = manifest.bytes()?;
    let laenge = u32::try_from(m.len()).map_err(|_| Code::ZuGross)?;
    let mut klartext = laenge.to_be_bytes().to_vec();
    klartext.extend_from_slice(&m);
    for d in &dateien {
        klartext.extend_from_slice(&d.bytes);
    }
    Ok((manifest, klartext))
}

/// The context of stage 4.
#[derive(Debug, Clone, Copy)]
pub struct Rahmen<'a> {
    /// `linux` or `windows` (the system that restores).
    pub system: &'a str,
    /// `erstellt_ms` of the head.
    pub erstellt_ms: u64,
    /// Bit 0 of the head.
    pub personenbezug: bool,
    /// The positive list.
    pub liste: &'a [Wurzel],
}

/// Stage 4: reads and checks the manifest and splits the data into the files.
///
/// # Errors
/// [`Code::Manifest`] for every break of section 5.
pub fn klartext_lesen(
    klartext: &[u8],
    rahmen: Rahmen<'_>,
) -> Result<(Manifest, Vec<Inhalt>), Code> {
    let f = Code::Manifest;
    if klartext.len() < 4 {
        return Err(f);
    }
    let laenge = usize::try_from(u32::from_be_bytes([
        klartext[0],
        klartext[1],
        klartext[2],
        klartext[3],
    ]))
    .map_err(|_| f)?;
    if laenge == 0 || klartext.len() - 4 < laenge {
        return Err(f);
    }
    let roh = &klartext[4..4 + laenge];
    let daten = &klartext[4 + laenge..];
    let wert: Value = serde_json::from_slice(roh).map_err(|_| f)?;
    // Canonical form byte for byte: rejects double keys, other orders and other spellings.
    let neu = formate::kette::kanonisch(&wert).map_err(|_| f)?;
    if neu.as_bytes() != roh {
        return Err(f);
    }
    let manifest = manifest_lesen(&wert, rahmen)?;
    let mut inhalt = Vec::with_capacity(manifest.eintraege.len());
    let mut pos = 0usize;
    for e in &manifest.eintraege {
        let n = usize::try_from(e.groesse).map_err(|_| f)?;
        let ende = pos.checked_add(n).ok_or(f)?;
        let bytes = daten.get(pos..ende).ok_or(f)?;
        if let Some(s) = &e.sha256
            && !gleich(sha256_hex(bytes).as_bytes(), s.as_bytes())
        {
            return Err(f);
        }
        inhalt.push(Inhalt {
            eintrag: e.clone(),
            bytes: bytes.to_vec(),
        });
        pos = ende;
    }
    if pos != daten.len() {
        return Err(f);
    }
    Ok((manifest, inhalt))
}

fn manifest_lesen(wert: &Value, rahmen: Rahmen<'_>) -> Result<Manifest, Code> {
    let f = Code::Manifest;
    let o = wert.as_object().ok_or(f)?;
    let felder: Vec<&str> = o.keys().map(String::as_str).collect();
    if felder
        != [
            "eintraege",
            "erstellt_ms",
            "fassung",
            "personenbezug",
            "produkt",
            "system",
        ]
    {
        return Err(f);
    }
    if o.get("fassung").and_then(Value::as_u64) != Some(1) {
        return Err(f);
    }
    let system = o.get("system").and_then(Value::as_str).ok_or(f)?;
    if system != rahmen.system {
        return Err(f);
    }
    let erstellt_ms = o.get("erstellt_ms").and_then(Value::as_u64).ok_or(f)?;
    let personenbezug = o.get("personenbezug").and_then(Value::as_bool).ok_or(f)?;
    let produkt = o.get("produkt").and_then(Value::as_str).ok_or(f)?;
    if erstellt_ms != rahmen.erstellt_ms
        || personenbezug != rahmen.personenbezug
        || produkt.is_empty()
    {
        return Err(f);
    }
    let mut eintraege = Vec::new();
    for e in o.get("eintraege").and_then(Value::as_array).ok_or(f)? {
        eintraege.push(eintrag_lesen(e, rahmen)?);
    }
    if eintraege
        .windows(2)
        .any(|p| p[0].schluessel() >= p[1].schluessel())
    {
        return Err(f);
    }
    let bezug = eintraege
        .iter()
        .any(|e| ist_personenbezug(&e.wurzel, &e.pfad));
    if bezug != personenbezug {
        return Err(f);
    }
    Ok(Manifest {
        system: system.into(),
        erstellt_ms,
        produkt: produkt.into(),
        personenbezug,
        eintraege,
    })
}

#[allow(
    clippy::many_single_char_names,
    reason = "f is the code, o, e, g and s the fields of one entry"
)]
fn eintrag_lesen(e: &Value, rahmen: Rahmen<'_>) -> Result<Eintrag, Code> {
    let f = Code::Manifest;
    let o = e.as_object().ok_or(f)?;
    let art = Art::aus_name(o.get("art").and_then(Value::as_str).ok_or(f)?).ok_or(f)?;
    let felder: Vec<&str> = o.keys().map(String::as_str).collect();
    let soll: &[&str] = if art == Art::Ordner {
        &["art", "person", "pfad", "wurzel"]
    } else {
        &["art", "groesse", "person", "pfad", "sha256", "wurzel"]
    };
    if felder != soll {
        return Err(f);
    }
    let wurzel_name = o.get("wurzel").and_then(Value::as_str).ok_or(f)?;
    let wurzel = rahmen
        .liste
        .iter()
        .find(|w| w.name == wurzel_name)
        .ok_or(f)?;
    let person = match o.get("person").ok_or(f)? {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        _ => return Err(f),
    };
    if wurzel.person != person.is_some() {
        return Err(f);
    }
    if let Some(p) = &person
        && !person_gueltig(p)
    {
        return Err(f);
    }
    let pfad = o.get("pfad").and_then(Value::as_str).ok_or(f)?;
    if !pfad_gueltig(pfad, rahmen.system) || wurzel.teil(pfad).is_none() {
        return Err(f);
    }
    let (groesse, sha256) = if art == Art::Ordner {
        (0, None)
    } else {
        let g = o.get("groesse").and_then(Value::as_u64).ok_or(f)?;
        let s = o.get("sha256").and_then(Value::as_str).ok_or(f)?;
        if s.len() != 64 || hex_lesen(s).is_none() {
            return Err(f);
        }
        (g, Some(s.to_owned()))
    };
    Ok(Eintrag {
        wurzel: wurzel_name.into(),
        person,
        pfad: pfad.into(),
        art,
        groesse,
        sha256,
    })
}

/// A path after section 5: 1 to 4096 bytes, parts not empty, `.` or `..`, no control byte; under Windows no `\` and no `:`.
#[must_use]
pub fn pfad_gueltig(pfad: &str, system: &str) -> bool {
    !pfad.is_empty()
        && pfad.len() <= 4096
        && !pfad.bytes().any(|b| b < 0x20 || b == 0x7f)
        && !(system == "windows" && (pfad.contains('\\') || pfad.contains(':')))
        && pfad
            .split('/')
            .all(|t| !t.is_empty() && t != "." && t != "..")
}

/// A person: an account name or a SID, without a separator, control byte or `..`.
#[must_use]
pub fn person_gueltig(person: &str) -> bool {
    !person.is_empty()
        && person.len() <= 256
        && person != "."
        && person != ".."
        && person
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pfade() {
        assert!(pfad_gueltig("a/b.json", "linux"));
        for p in ["", "/a", "a/", "a//b", "./a", "a/../b", "a\u{1}"] {
            assert!(!pfad_gueltig(p, "linux"), "{p:?}");
        }
        assert!(!pfad_gueltig("a:b", "windows"));
        assert!(!pfad_gueltig("a\\b", "windows"));
        assert!(pfad_gueltig("a:b", "linux"));
        assert!(pfad_gueltig(&"a".repeat(4096), "linux"));
        assert!(!pfad_gueltig(&"a".repeat(4097), "linux"));
    }

    #[test]
    fn personen() {
        assert!(person_gueltig("p-a01"));
        assert!(person_gueltig("S-1-5-21-1-2-3-1001"));
        for p in ["", ".", "..", "a/b", "a b"] {
            assert!(!person_gueltig(p), "{p:?}");
        }
    }
}

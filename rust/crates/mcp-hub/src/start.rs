//! The start file of the hub (contract `mcp-hub`, section 2): JSON in RFC 8785, at most [`START_MAX`] bytes, closed form.
//! A file outside the form ends the hub with exit 78 before it reads stdio (`hub.start_ungueltig`).

use std::path::PathBuf;

use formate::kette::kanonisch;
use serde_json::Value;

/// Largest start file in bytes.
pub const START_MAX: usize = 65_536;
/// Most servers of one session.
pub const SERVER_MAX: usize = 16;
/// The default of `daten_max` (section 5, point 7).
pub const DATEN_MAX_VORGABE: u64 = 1_048_576;
/// The largest `daten_max`: the largest answer of the key holder (contract `halter`, `mcp.rs`).
pub const DATEN_MAX_GRENZE: u64 = 33_554_432;

/// Where the decision point is (contract `stelle`, section 14.1): the folder of its sockets and its uid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StelleOrt {
    /// The absolute folder of `stelle-hub.sock`.
    pub ordner: PathBuf,
    /// The expected uid of the point.
    pub uid: u32,
}

/// A start file in its closed form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// The session.
    pub sitzung: String,
    /// The run.
    pub lauf: String,
    /// The pseudonym of the person.
    pub person: String,
    /// The servers, without doubles, in the order of the file.
    pub server: Vec<String>,
    /// The folder of the pinned lists.
    pub stand: PathBuf,
    /// The decision point.
    pub stelle: StelleOrt,
    /// The largest result of one call in bytes (RFC 8785) that goes to the harness.
    pub daten_max: u64,
}

/// The start file is outside the form (`hub.start_ungueltig`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartUngueltig;

/// `^[a-z0-9][a-z0-9._-]{0,63}$`.
#[must_use]
pub fn ist_kennung(t: &str) -> bool {
    let b = t.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(*c, b'.' | b'_' | b'-')
        })
}

/// `^ps_[0-9a-f]{32}$`.
#[must_use]
pub fn ist_person(t: &str) -> bool {
    t.len() == 35
        && t.starts_with("ps_")
        && t[3..]
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn abs_pfad(v: &Value) -> Option<PathBuf> {
    v.as_str()
        .filter(|t| t.starts_with('/') && !t.contains('\0') && t.len() <= 4096)
        .filter(|t| !t.split('/').any(|s| s == "." || s == ".."))
        .map(PathBuf::from)
}

/// Reads the bytes of a start file.
///
/// # Errors
/// [`StartUngueltig`] for anything outside the form, also for bytes that are not exactly RFC 8785 (so no key twice).
pub fn lesen(bytes: &[u8]) -> Result<Start, StartUngueltig> {
    let f = StartUngueltig;
    if bytes.len() > START_MAX {
        return Err(f);
    }
    let v: Value = serde_json::from_slice(bytes).map_err(|_| f)?;
    if kanonisch(&v).map_err(|_| f)?.as_bytes() != bytes {
        return Err(f);
    }
    let o = v.as_object().ok_or(f)?;
    let pflicht = [
        "fassung", "lauf", "person", "server", "sitzung", "stand", "stelle",
    ];
    if !pflicht.iter().all(|k| o.contains_key(*k))
        || o.keys()
            .any(|k| !pflicht.contains(&k.as_str()) && k != "daten_max")
    {
        return Err(f);
    }
    if !o["fassung"].is_u64() || o["fassung"].as_u64() != Some(1) {
        return Err(f);
    }
    let text = |k: &str| o[k].as_str().ok_or(f);
    let sitzung = text("sitzung")?;
    let lauf = text("lauf")?;
    let person = text("person")?;
    if !ist_kennung(sitzung) || !ist_kennung(lauf) || !ist_person(person) {
        return Err(f);
    }
    let liste = o["server"].as_array().ok_or(f)?;
    if liste.is_empty() || liste.len() > SERVER_MAX {
        return Err(f);
    }
    let mut server: Vec<String> = Vec::new();
    for s in liste {
        let s = s.as_str().ok_or(f)?;
        // section 3: the hub splits a name at the harness at the first `__`, so a server never holds it
        if !ist_kennung(s) || s.contains("__") || server.iter().any(|x| x == s) {
            return Err(f);
        }
        server.push(s.to_owned());
    }
    let stand = abs_pfad(&o["stand"]).ok_or(f)?;
    let st = o["stelle"].as_object().ok_or(f)?;
    if st.len() != 2 {
        return Err(f);
    }
    let ordner = abs_pfad(st.get("ordner").ok_or(f)?).ok_or(f)?;
    let uid = st
        .get("uid")
        .filter(|u| u.is_u64())
        .and_then(Value::as_u64)
        .and_then(|u| u32::try_from(u).ok())
        .ok_or(f)?;
    let daten_max = match o.get("daten_max") {
        None => DATEN_MAX_VORGABE,
        Some(d) => d
            .as_u64()
            .filter(|n| d.is_u64() && (1..=DATEN_MAX_GRENZE).contains(n))
            .ok_or(f)?,
    };
    Ok(Start {
        sitzung: sitzung.to_owned(),
        lauf: lauf.to_owned(),
        person: person.to_owned(),
        server,
        stand,
        stelle: StelleOrt { ordner, uid },
        daten_max,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn gut() -> Value {
        json!({"fassung": 1, "lauf": "l-1", "person": format!("ps_{}", "a1".repeat(16)), "server": ["gateway"],
            "sitzung": "s-1", "stand": "/var/lib/hub/s-1", "stelle": {"ordner": "/run/werkbank/stelle", "uid": 990}})
    }

    fn bytes(v: &Value) -> Vec<u8> {
        kanonisch(v).expect("canonical").into_bytes()
    }

    #[test]
    fn a_valid_file_is_read() {
        let s = lesen(&bytes(&gut())).expect("start");
        assert_eq!(s.server, ["gateway"]);
        assert_eq!(s.stelle.uid, 990);
        assert_eq!(s.daten_max, DATEN_MAX_VORGABE);
        let mut d = gut();
        d["daten_max"] = json!(4096);
        assert_eq!(lesen(&bytes(&d)).expect("start").daten_max, 4096);
    }

    #[test]
    fn every_violation_is_refused() {
        let mut faelle: Vec<Value> = Vec::new();
        for (k, wert) in [
            ("fassung", json!(2)),
            ("fassung", json!("1")),
            ("sitzung", json!("S-1")),
            ("lauf", json!("")),
            ("person", json!("ps_x")),
            ("server", json!([])),
            ("server", json!(["a", "a"])),
            ("server", json!(["a__b"])),
            ("server", json!(["_a"])),
            (
                "server",
                json!((0..17).map(|i| format!("s{i}")).collect::<Vec<_>>()),
            ),
            ("stand", json!("relativ")),
            ("stand", json!("/a/../b")),
            ("stelle", json!({"ordner": "/a"})),
            ("stelle", json!({"ordner": "/a", "uid": -1})),
            ("stelle", json!({"ordner": "/a", "uid": 1, "x": 1})),
            ("daten_max", json!(0)),
            ("daten_max", json!(DATEN_MAX_GRENZE + 1)),
            ("neu", json!(1)),
        ] {
            let mut v = gut();
            v[k] = wert;
            faelle.push(v);
        }
        let mut ohne = gut();
        ohne.as_object_mut().expect("object").remove("stand");
        faelle.push(ohne);
        for v in &faelle {
            assert_eq!(lesen(&bytes(v)), Err(StartUngueltig), "{v}");
        }
        // not canonical: a space, and a key twice
        assert_eq!(lesen(b"{ }"), Err(StartUngueltig));
        let text = String::from_utf8(bytes(&gut())).expect("utf-8");
        let doppelt = text.replacen("{\"fassung\":1,", "{\"fassung\":1,\"fassung\":1,", 1);
        assert_eq!(lesen(doppelt.as_bytes()), Err(StartUngueltig));
        assert_eq!(lesen(&b" ".repeat(START_MAX + 1)), Err(StartUngueltig));
    }
}

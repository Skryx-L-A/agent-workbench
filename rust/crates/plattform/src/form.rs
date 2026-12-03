//! Stages 2 to 8 of a request: strict JSON, the op, the keys, the required fields, the types, the forms and the bounds.
//!
//! Each stage is checked over the whole request before the next one, so the answer is the code of the first stage the
//! request violates, whatever the order of its keys.

use std::collections::BTreeSet;
use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

use crate::antwort::Code;

/// The folder key: 64 small hex characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ordner(String);

impl Ordner {
    /// Checks the form (stage 7).
    ///
    /// # Errors
    /// `dienst.form` if `s` is not 64 characters of `0` to `9` and `a` to `f`.
    pub fn aus_text(s: &str) -> Result<Self, Code> {
        if s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            Ok(Self(s.to_owned()))
        } else {
            Err(Code::Form)
        }
    }

    /// The key as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A session name of the form `^[a-z0-9][a-z0-9._-]{0,63}$`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sitzung(String);

impl Sitzung {
    /// Checks the form (stage 7).
    ///
    /// # Errors
    /// `dienst.form` if `s` breaks the form.
    pub fn aus_text(s: &str) -> Result<Self, Code> {
        let b = s.as_bytes();
        let anfang = |c: u8| c.is_ascii_digit() || c.is_ascii_lowercase();
        if (1..=64).contains(&b.len())
            && anfang(b[0])
            && b[1..].iter().all(|c| anfang(*c) || b"._-".contains(c))
        {
            Ok(Self(s.to_owned()))
        } else {
            Err(Code::Form)
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What `peer` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peer {
    /// The owner of a TCP connection on the loopback (`tcp`).
    Tcp {
        /// The local port of the asking side.
        lokal: u16,
        /// The port of the other side.
        fern: u16,
    },
    /// A process (`pid`).
    Pid(u32),
}

/// A request that passed the stages 1 to 8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Anfrage {
    /// `projekt_neu`.
    ProjektNeu {
        /// The folder key.
        ordner: Ordner,
    },
    /// `lauf_start`.
    LaufStart {
        /// The folder key.
        ordner: Ordner,
        /// The session.
        sitzung: Sitzung,
        /// The suspended agent.
        pid: u32,
        /// The session ports, 1 to 4, each once.
        ports: Vec<u16>,
    },
    /// `lauf_zustand`.
    LaufZustand {
        /// The session.
        sitzung: Sitzung,
    },
    /// `lauf_ende`.
    LaufEnde {
        /// The session.
        sitzung: Sitzung,
    },
    /// `projekt_loeschen`.
    ProjektLoeschen {
        /// The folder key.
        ordner: Ordner,
    },
    /// `peer`.
    Peer(Peer),
}

/// The ops of the table, with their keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// `projekt_neu`.
    ProjektNeu,
    /// `lauf_start`.
    LaufStart,
    /// `lauf_zustand`.
    LaufZustand,
    /// `lauf_ende`.
    LaufEnde,
    /// `projekt_loeschen`.
    ProjektLoeschen,
    /// `peer`.
    Peer,
}

impl Op {
    /// All ops of the table.
    pub const ALLE: [Op; 6] = [
        Op::ProjektNeu,
        Op::LaufStart,
        Op::LaufZustand,
        Op::LaufEnde,
        Op::ProjektLoeschen,
        Op::Peer,
    ];

    /// The op as it stands in a request, such as `lauf_start`: a fixed word of the table, never text of the request.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Op::ProjektNeu => "projekt_neu",
            Op::LaufStart => "lauf_start",
            Op::LaufZustand => "lauf_zustand",
            Op::LaufEnde => "lauf_ende",
            Op::ProjektLoeschen => "projekt_loeschen",
            Op::Peer => "peer",
        }
    }

    fn aus_text(s: &str) -> Option<Op> {
        match s {
            "projekt_neu" => Some(Op::ProjektNeu),
            "lauf_start" => Some(Op::LaufStart),
            "lauf_zustand" => Some(Op::LaufZustand),
            "lauf_ende" => Some(Op::LaufEnde),
            "projekt_loeschen" => Some(Op::ProjektLoeschen),
            "peer" => Some(Op::Peer),
            _ => None,
        }
    }

    /// The keys the op allows besides `op`.
    fn erlaubt(self) -> &'static [&'static str] {
        match self {
            Op::ProjektNeu | Op::ProjektLoeschen => &["ordner"],
            Op::LaufStart => &["ordner", "sitzung", "pid", "ports"],
            Op::LaufZustand | Op::LaufEnde => &["sitzung"],
            Op::Peer => &["tcp", "pid"],
        }
    }

    /// The keys the op requires; `peer` requires exactly one of its two keys instead.
    fn pflicht(self) -> &'static [&'static str] {
        match self {
            Op::Peer => &[],
            andere => andere.erlaubt(),
        }
    }
}

/// The keys of `tcp`.
const TCP: [&str; 2] = ["lokal", "fern"];

/// Stages 2 to 8 of one line without its LF.
///
/// # Errors
/// The code of the first stage the line violates.
pub fn pruefen(zeile: &[u8]) -> Result<Anfrage, Code> {
    pruefen_mit_op(zeile).1
}

/// Stages 2 to 8 of one line without its LF, as [`pruefen`], and the op of the line once stage 3 passed: `None` for a line that
/// breaks stage 2 or 3. The op goes only to the protocol line of a refusal ([`crate::ereignis`]).
pub fn pruefen_mit_op(zeile: &[u8]) -> (Option<Op>, Result<Anfrage, Code>) {
    let obj = match lesen(zeile) {
        Ok(obj) => obj,
        Err(code) => return (None, Err(code)),
    };
    let Some(op) = (match obj.get("op") {
        Some(Value::String(s)) => Op::aus_text(s),
        _ => None,
    }) else {
        return (None, Err(Code::OpUnbekannt));
    };
    let rest = schluessel(&obj, op)
        .and_then(|()| pflicht(&obj, op))
        .and_then(|()| felder(&obj, op));
    (Some(op), rest)
}

/// Stage 2: UTF-8 without BOM, one JSON object, no duplicate key.
fn lesen(zeile: &[u8]) -> Result<Map<String, Value>, Code> {
    if zeile.starts_with(b"\xef\xbb\xbf") {
        return Err(Code::JsonUngueltig);
    }
    match serde_json::from_slice::<OhneDoppel>(zeile) {
        Ok(OhneDoppel(Value::Object(obj))) => Ok(obj),
        _ => Err(Code::JsonUngueltig),
    }
}

/// Stage 4: no key outside the form of the op, also inside `tcp`.
fn schluessel(obj: &Map<String, Value>, op: Op) -> Result<(), Code> {
    let fremd =
        |o: &Map<String, Value>, erlaubt: &[&str]| o.keys().any(|k| !erlaubt.contains(&k.as_str()));
    if obj
        .keys()
        .any(|k| k != "op" && !op.erlaubt().contains(&k.as_str()))
    {
        return Err(Code::SchluesselUnbekannt);
    }
    if let Some(Value::Object(tcp)) = obj.get("tcp")
        && fremd(tcp, &TCP)
    {
        return Err(Code::SchluesselUnbekannt);
    }
    Ok(())
}

/// Stage 5: every required field; `peer` with exactly one of `tcp` and `pid`, and `tcp` with both of its keys.
fn pflicht(obj: &Map<String, Value>, op: Op) -> Result<(), Code> {
    if !op.pflicht().iter().all(|k| obj.contains_key(*k)) {
        return Err(Code::SchluesselFehlt);
    }
    if op == Op::Peer && obj.contains_key("tcp") == obj.contains_key("pid") {
        return Err(Code::SchluesselFehlt);
    }
    if let Some(Value::Object(tcp)) = obj.get("tcp")
        && !TCP.iter().all(|k| tcp.contains_key(*k))
    {
        return Err(Code::SchluesselFehlt);
    }
    Ok(())
}

/// The value of a field; a field that stage 5 let pass is there, `null` stands for nothing else.
fn wert<'a>(obj: &'a Map<String, Value>, k: &str) -> &'a Value {
    obj.get(k).unwrap_or(&Value::Null)
}

/// The earliest of the codes of the fields (stages 6 to 8 over the whole request).
fn fruehester(codes: &[Option<Code>]) -> Result<(), Code> {
    match codes.iter().flatten().min() {
        Some(code) => Err(*code),
        None => Ok(()),
    }
}

/// Stages 6 to 8 over all fields of the op, then the request.
fn felder(obj: &Map<String, Value>, op: Op) -> Result<Anfrage, Code> {
    match op {
        Op::ProjektNeu | Op::ProjektLoeschen => {
            let ordner = ordner(wert(obj, "ordner"))?;
            Ok(if op == Op::ProjektNeu {
                Anfrage::ProjektNeu { ordner }
            } else {
                Anfrage::ProjektLoeschen { ordner }
            })
        }
        Op::LaufZustand | Op::LaufEnde => {
            let sitzung = sitzung(wert(obj, "sitzung"))?;
            Ok(if op == Op::LaufZustand {
                Anfrage::LaufZustand { sitzung }
            } else {
                Anfrage::LaufEnde { sitzung }
            })
        }
        Op::LaufStart => {
            let o = ordner(wert(obj, "ordner"));
            let s = sitzung(wert(obj, "sitzung"));
            let p = pid(wert(obj, "pid"));
            let l = ports(wert(obj, "ports"));
            fruehester(&[
                o.as_ref().err().copied(),
                s.as_ref().err().copied(),
                p.err(),
                l.as_ref().err().copied(),
            ])?;
            Ok(Anfrage::LaufStart {
                ordner: o?,
                sitzung: s?,
                pid: p?,
                ports: l?,
            })
        }
        Op::Peer => match obj.get("tcp") {
            Some(t) => tcp(t).map(Anfrage::Peer),
            None => pid(wert(obj, "pid")).map(|p| Anfrage::Peer(Peer::Pid(p))),
        },
    }
}

fn ordner(v: &Value) -> Result<Ordner, Code> {
    v.as_str().ok_or(Code::TypFalsch).and_then(Ordner::aus_text)
}

fn sitzung(v: &Value) -> Result<Sitzung, Code> {
    v.as_str()
        .ok_or(Code::TypFalsch)
        .and_then(Sitzung::aus_text)
}

/// Stage 6: an integer in JSON is a number without fraction and exponent; `serde_json` gives such a number as `i64` or
/// `u64`. An integer above `u64::MAX` it gives as a float, so such a number counts as a bad type here and not as a
/// broken bound (stage 6 instead of 8; refused either way).
fn ganz(v: &Value) -> Result<Option<u64>, Code> {
    match v {
        Value::Number(n) if n.is_u64() || n.is_i64() => Ok(n.as_u64()),
        _ => Err(Code::TypFalsch),
    }
}

/// An integer in `1..=max`; a negative one is outside the bounds (stage 8).
fn in_grenzen(n: Option<u64>, max: u64) -> Result<u64, Code> {
    n.filter(|n| (1..=max).contains(n)).ok_or(Code::Grenze)
}

fn pid(v: &Value) -> Result<u32, Code> {
    let n = in_grenzen(ganz(v)?, u64::from(u32::MAX))?;
    u32::try_from(n).map_err(|_| Code::Grenze)
}

fn port(n: Option<u64>) -> Result<u16, Code> {
    let n = in_grenzen(n, u64::from(u16::MAX))?;
    u16::try_from(n).map_err(|_| Code::Grenze)
}

fn ports(v: &Value) -> Result<Vec<u16>, Code> {
    let liste = v.as_array().ok_or(Code::TypFalsch)?;
    let zahlen = liste.iter().map(ganz).collect::<Result<Vec<_>, _>>()?;
    let ports = zahlen
        .into_iter()
        .map(port)
        .collect::<Result<Vec<_>, _>>()?;
    let verschieden: BTreeSet<u16> = ports.iter().copied().collect();
    if (1..=4).contains(&ports.len()) && verschieden.len() == ports.len() {
        Ok(ports)
    } else {
        Err(Code::Grenze)
    }
}

fn tcp(v: &Value) -> Result<Peer, Code> {
    let t = v.as_object().ok_or(Code::TypFalsch)?;
    let (lokal, fern) = (ganz(wert(t, "lokal"))?, ganz(wert(t, "fern"))?);
    Ok(Peer::Tcp {
        lokal: port(lokal)?,
        fern: port(fern)?,
    })
}

/// A `Value` that was read without a duplicate key (the pattern of the crate `datentor`).
struct OhneDoppel(Value);

/// Reads the values of the visitor; every container recurses through [`OhneDoppel`].
struct Besucher;

impl<'de> Visitor<'de> for Besucher {
    type Value = OhneDoppel;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_bool<E: de::Error>(self, b: bool) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::Bool(b)))
    }

    fn visit_i64<E: de::Error>(self, n: i64) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::Number(n.into())))
    }

    fn visit_u64<E: de::Error>(self, n: u64) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::Number(n.into())))
    }

    fn visit_f64<E: de::Error>(self, n: f64) -> Result<OhneDoppel, E> {
        Number::from_f64(n)
            .map(|n| OhneDoppel(Value::Number(n)))
            .ok_or_else(|| E::custom("number is not finite"))
    }

    fn visit_str<E: de::Error>(self, s: &str) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::String(s.to_owned())))
    }

    fn visit_unit<E: de::Error>(self) -> Result<OhneDoppel, E> {
        Ok(OhneDoppel(Value::Null))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<OhneDoppel, A::Error> {
        let mut liste = Vec::new();
        while let Some(OhneDoppel(x)) = seq.next_element()? {
            liste.push(x);
        }
        Ok(OhneDoppel(Value::Array(liste)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<OhneDoppel, A::Error> {
        let mut objekt = Map::new();
        while let Some(schluessel) = map.next_key::<String>()? {
            let OhneDoppel(wert) = map.next_value()?;
            if objekt.contains_key(&schluessel) {
                return Err(de::Error::custom("duplicate key"));
            }
            objekt.insert(schluessel, wert);
        }
        Ok(OhneDoppel(Value::Object(objekt)))
    }
}

impl<'de> Deserialize<'de> for OhneDoppel {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Besucher)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const O: &str = "3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f3f";

    fn p(text: &str) -> Result<Anfrage, Code> {
        pruefen(text.as_bytes())
    }

    fn start(rest: &str) -> String {
        format!(r#"{{"op":"lauf_start","ordner":"{O}","sitzung":"s-1","pid":4242{rest}}}"#)
    }

    #[test]
    fn jede_op_der_tabelle() {
        let ordner = Ordner::aus_text(O).expect("Form");
        let sitzung = Sitzung::aus_text("s-1").expect("Form");
        assert_eq!(
            p(&format!(r#"{{"op":"projekt_neu","ordner":"{O}"}}"#)),
            Ok(Anfrage::ProjektNeu {
                ordner: ordner.clone()
            })
        );
        assert_eq!(
            p(&format!(r#"{{"op":"projekt_loeschen","ordner":"{O}"}}"#)),
            Ok(Anfrage::ProjektLoeschen {
                ordner: ordner.clone()
            })
        );
        assert_eq!(
            p(&start(r#","ports":[50101,50102]"#)),
            Ok(Anfrage::LaufStart {
                ordner,
                sitzung: sitzung.clone(),
                pid: 4242,
                ports: vec![50101, 50102]
            })
        );
        assert_eq!(
            p(r#"{"op":"lauf_zustand","sitzung":"s-1"}"#),
            Ok(Anfrage::LaufZustand {
                sitzung: sitzung.clone()
            })
        );
        assert_eq!(
            p(r#"{"op":"lauf_ende","sitzung":"s-1"}"#),
            Ok(Anfrage::LaufEnde { sitzung })
        );
        assert_eq!(
            p(r#"{"op":"peer","pid":7}"#),
            Ok(Anfrage::Peer(Peer::Pid(7)))
        );
        assert_eq!(
            p(r#"{"op":"peer","tcp":{"fern":2,"lokal":1}}"#),
            Ok(Anfrage::Peer(Peer::Tcp { lokal: 1, fern: 2 }))
        );
    }

    #[test]
    fn stufe_2_streng() {
        for t in [
            "\u{feff}{\"op\":\"peer\",\"pid\":1}",
            "[1]",
            "\"peer\"",
            "",
            "{\"op\":\"peer\",\"pid\":1}{}",
            "{\"op\":\"peer\",\"pid\":1,\"pid\":2}",
            "{\"op\":\"peer\",\"tcp\":{\"lokal\":1,\"lokal\":1,\"fern\":2}}",
        ] {
            assert_eq!(p(t), Err(Code::JsonUngueltig), "{t:?}");
        }
        assert_eq!(
            pruefen(b"{\"op\":\"peer\",\"pid\":1,\"x\":\"\xff\"}"),
            Err(Code::JsonUngueltig)
        );
        // a BOM is refused even where JSON would skip it as text: the bytes, not the decoded text, decide
        assert_eq!(pruefen(b"\xef\xbb\xbf{}"), Err(Code::JsonUngueltig));
    }

    #[test]
    fn stufe_3_die_op() {
        for t in [
            "{}",
            r#"{"op":1}"#,
            r#"{"op":null}"#,
            r#"{"op":"Peer","pid":1}"#,
            r#"{"op":"lauf"}"#,
        ] {
            assert_eq!(p(t), Err(Code::OpUnbekannt), "{t}");
        }
    }

    #[test]
    fn stufe_4_vor_5_bis_8() {
        assert_eq!(
            p(r#"{"op":"lauf_ende","sitzung":"s-1","x":1}"#),
            Err(Code::SchluesselUnbekannt)
        );
        // stage 4 comes before a missing field (5) and a bad type (6)
        assert_eq!(
            p(r#"{"op":"lauf_start","port":1}"#),
            Err(Code::SchluesselUnbekannt)
        );
        assert_eq!(
            p(r#"{"op":"peer","tcp":{"lokal":1,"fern":2,"x":3}}"#),
            Err(Code::SchluesselUnbekannt)
        );
        assert_eq!(
            p(r#"{"op":"peer","tcp":{"lokal":1,"x":3},"pid":1}"#),
            Err(Code::SchluesselUnbekannt)
        );
        assert_eq!(
            p(r#"{"op":"peer","tcp":{"lokal":1,"fern":2},"pid":1}"#),
            Err(Code::SchluesselFehlt)
        );
    }

    #[test]
    fn stufe_5_pflichtfelder() {
        assert_eq!(p(r#"{"op":"lauf_ende"}"#), Err(Code::SchluesselFehlt));
        assert_eq!(p(r#"{"op":"lauf_zustand"}"#), Err(Code::SchluesselFehlt));
        assert_eq!(p(r#"{"op":"projekt_neu"}"#), Err(Code::SchluesselFehlt));
        assert_eq!(
            p(r#"{"op":"projekt_loeschen"}"#),
            Err(Code::SchluesselFehlt)
        );
        assert_eq!(p(&start("")), Err(Code::SchluesselFehlt));
        assert_eq!(p(r#"{"op":"peer"}"#), Err(Code::SchluesselFehlt));
        assert_eq!(
            p(r#"{"op":"peer","tcp":{"lokal":1}}"#),
            Err(Code::SchluesselFehlt)
        );
        assert_eq!(
            p(r#"{"op":"peer","tcp":{"fern":1}}"#),
            Err(Code::SchluesselFehlt)
        );
        // a missing field comes before a bad type
        assert_eq!(
            p(r#"{"op":"lauf_start","ordner":1,"sitzung":2,"pid":"x"}"#),
            Err(Code::SchluesselFehlt)
        );
    }

    #[test]
    fn stufe_6_typen() {
        for t in [
            start(r#","ports":[1.0]"#),
            start(r#","ports":["1"]"#),
            start(r#","ports":{}"#),
            r#"{"op":"lauf_ende","sitzung":1}"#.to_owned(),
            r#"{"op":"lauf_zustand","sitzung":null}"#.to_owned(),
            r#"{"op":"projekt_neu","ordner":["x"]}"#.to_owned(),
            r#"{"op":"peer","pid":true}"#.to_owned(),
            r#"{"op":"peer","pid":1e3}"#.to_owned(),
            r#"{"op":"peer","tcp":[1,2]}"#.to_owned(),
            r#"{"op":"peer","tcp":{"lokal":"1","fern":2}}"#.to_owned(),
            r#"{"op":"peer","tcp":{"lokal":1,"fern":2.5}}"#.to_owned(),
            // a bound broken in one key does not hide a bad type in the other
            r#"{"op":"peer","tcp":{"lokal":0,"fern":"2"}}"#.to_owned(),
        ] {
            assert_eq!(p(&t), Err(Code::TypFalsch), "{t}");
        }
    }

    #[test]
    fn die_frueheste_stufe_gilt_ueber_alle_felder() {
        let s = |ordner: &str, sitzung: &str, pid: &str, ports: &str| {
            p(&format!(
                r#"{{"op":"lauf_start","ordner":{ordner},"sitzung":{sitzung},"pid":{pid},"ports":{ports}}}"#
            ))
        };
        let o = format!("\"{O}\"");
        // in the order of the fields the later field has the earlier stage
        assert_eq!(s("\"X\"", "\"s-1\"", "\"1\"", "[1]"), Err(Code::TypFalsch));
        assert_eq!(s("\"X\"", "\"s-1\"", "0", "[1]"), Err(Code::Form));
        assert_eq!(s(&o, "\"S\"", "1", "[\"1\"]"), Err(Code::TypFalsch));
        assert_eq!(s(&o, "\"s\"", "0", "[1.5]"), Err(Code::TypFalsch));
        assert_eq!(s(&o, "\"S\"", "0", "[1]"), Err(Code::Form));
        assert_eq!(s(&o, "\"s\"", "0", "[1]"), Err(Code::Grenze));
        assert_eq!(s(&o, "\"s\"", "1", "[]"), Err(Code::Grenze));
        assert_eq!(s(&o, "1", "1", "[1]"), Err(Code::TypFalsch));
        assert_eq!(s(&o, "\"s\"", "1", "[1]").map(|_| ()), Ok(()));
    }

    #[test]
    fn stufe_7_formen() {
        assert_eq!(
            Ordner::aus_text(O).map(|o| o.as_str().to_owned()),
            Ok(O.to_owned())
        );
        assert_eq!(
            Ordner::aus_text(&"0123456789abcdef".repeat(4)).map(|_| ()),
            Ok(())
        );
        for o in [
            "3F".repeat(32),
            "3f".repeat(31),
            format!("{O}3"),
            format!("{}g", &O[..63]),
            String::new(),
        ] {
            assert_eq!(Ordner::aus_text(&o), Err(Code::Form), "{o}");
        }
        for s in ["s", "0", "a.b_c-d", &"a".repeat(64), "9z"] {
            assert_eq!(
                Sitzung::aus_text(s).map(|x| x.as_str().to_owned()),
                Ok(s.to_owned()),
                "{s}"
            );
        }
        for s in [
            "",
            "S-1",
            "-s",
            ".s",
            "_s",
            "s/1",
            "s 1",
            "ä",
            &"a".repeat(65),
        ] {
            assert_eq!(Sitzung::aus_text(s), Err(Code::Form), "{s}");
        }
        assert_eq!(p(r#"{"op":"lauf_zustand","sitzung":"S"}"#), Err(Code::Form));
        assert_eq!(
            p(r#"{"op":"projekt_loeschen","ordner":"x"}"#),
            Err(Code::Form)
        );
    }

    #[test]
    fn stufe_8_grenzen() {
        assert_eq!(
            p(r#"{"op":"peer","pid":4294967295}"#),
            Ok(Anfrage::Peer(Peer::Pid(u32::MAX)))
        );
        assert_eq!(
            p(r#"{"op":"peer","pid":1}"#),
            Ok(Anfrage::Peer(Peer::Pid(1)))
        );
        for t in [
            r#"{"op":"peer","pid":4294967296}"#,
            r#"{"op":"peer","pid":0}"#,
            r#"{"op":"peer","pid":-1}"#,
            r#"{"op":"peer","pid":18446744073709551615}"#,
            r#"{"op":"peer","tcp":{"lokal":65536,"fern":1}}"#,
            r#"{"op":"peer","tcp":{"lokal":1,"fern":0}}"#,
            r#"{"op":"peer","tcp":{"lokal":-5,"fern":1}}"#,
        ] {
            assert_eq!(p(t), Err(Code::Grenze), "{t}");
        }
        assert_eq!(
            p(r#"{"op":"peer","tcp":{"lokal":65535,"fern":1}}"#),
            Ok(Anfrage::Peer(Peer::Tcp {
                lokal: 65535,
                fern: 1
            }))
        );
        let ports = |l: &str| p(&start(&format!(r#","ports":{l}"#)));
        assert_eq!(ports("[1,2,3,65535]").map(|_| ()), Ok(()));
        for l in [
            "[]",
            "[1,2,3,4,5]",
            "[1,1]",
            "[2,1,2]",
            "[0]",
            "[65536]",
            "[-1]",
        ] {
            assert_eq!(ports(l), Err(Code::Grenze), "{l}");
        }
    }

    #[test]
    fn der_besucher_nennt_was_er_erwartet() {
        let e =
            <serde_json::Error as de::Error>::invalid_type(de::Unexpected::Bytes(b"x"), &Besucher);
        assert!(e.to_string().ends_with("expected any JSON value"), "{e}");
    }

    #[test]
    fn der_leser_gibt_dieselben_werte_wie_serde_json() {
        for t in [
            r#"{"a":[1,-2,1.5,true,false,null,"x",{"b":{}}]}"#,
            r#"{"op":"peer","pid":18446744073709551615}"#,
        ] {
            let soll: Value = serde_json::from_str(t).expect("JSON");
            assert_eq!(lesen(t.as_bytes()).map(Value::Object), Ok(soll), "{t}");
        }
    }

    #[test]
    fn das_wort_jeder_op_ist_das_der_tabelle() {
        for op in Op::ALLE {
            assert_eq!(Op::aus_text(op.text()), Some(op), "{op:?}");
        }
        let woerter: Vec<&str> = Op::ALLE.iter().map(|o| o.text()).collect();
        assert_eq!(
            woerter,
            [
                "projekt_neu",
                "lauf_start",
                "lauf_zustand",
                "lauf_ende",
                "projekt_loeschen",
                "peer"
            ]
        );
    }

    #[test]
    fn die_op_steht_ab_stufe_4_fest() {
        let mit = |t: &str| pruefen_mit_op(t.as_bytes());
        // stage 2 and 3: no op
        assert_eq!(mit("{"), (None, Err(Code::JsonUngueltig)));
        assert_eq!(mit(r#"{"op":"setze"}"#), (None, Err(Code::OpUnbekannt)));
        assert_eq!(mit(r#"{"op":4}"#), (None, Err(Code::OpUnbekannt)));
        assert_eq!(mit(r#"{"sitzung":"s-1"}"#), (None, Err(Code::OpUnbekannt)));
        // stages 4 to 8: the op of the line
        assert_eq!(
            mit(r#"{"op":"lauf_ende","sitzung":"s-1","x":1}"#),
            (Some(Op::LaufEnde), Err(Code::SchluesselUnbekannt))
        );
        assert_eq!(
            mit(r#"{"op":"lauf_zustand"}"#),
            (Some(Op::LaufZustand), Err(Code::SchluesselFehlt))
        );
        assert_eq!(
            mit(r#"{"op":"lauf_ende","sitzung":4}"#),
            (Some(Op::LaufEnde), Err(Code::TypFalsch))
        );
        assert_eq!(
            mit(&start(r#","ports":[0]"#)),
            (Some(Op::LaufStart), Err(Code::Grenze))
        );
        // a valid line: the op and the same request as `pruefen`
        let t = start(r#","ports":[1]"#);
        let (op, anfrage) = mit(&t);
        assert_eq!(op, Some(Op::LaufStart));
        assert_eq!(anfrage, p(&t));
        assert!(anfrage.is_ok());
        let (op, anfrage) = mit(r#"{"op":"peer","pid":7}"#);
        assert_eq!((op, anfrage.is_ok()), (Some(Op::Peer), true));
    }
}

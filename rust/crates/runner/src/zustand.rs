//! The configuration (contract `runner`, section 5.1) and the files of the state folder (section 5.2) as values and bytes. Pure:
//! the file system is the business of [`crate::ablage`].

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value, json};
use vergabe::empfang::Ausgang;
use vergabe::form::{
    felder_genau, ganzzahl, ist_hex, ist_person, ist_sitzung, ist_vergabe, lies_streng,
    schluessel_lesen, schluessel_text, text, zahlen_sicher, zeit,
};

/// The largest configuration and the largest file of the state folder the runner reads.
pub const GROESSTE_DATEI: usize = 4_194_304;

/// The longest path in the configuration.
const LAENGSTER_PFAD: usize = 4096;

/// The configuration: closed form `{"fassung": 1, "server", "dienst_socket", "zustand"}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Konfiguration {
    /// The address of the assignment point, `https://host[:port]/pfad`.
    pub server: String,
    /// The socket of the core service, an absolute path.
    pub dienst_socket: String,
    /// The state folder, an absolute path.
    pub zustand: String,
}

/// Reads the configuration from its bytes; `None` for every deviation (exit 78).
#[must_use]
pub fn konfiguration_lesen(bytes: &[u8]) -> Option<Konfiguration> {
    if bytes.len() > GROESSTE_DATEI {
        return None;
    }
    let Value::Object(o) = lies_streng(bytes)? else {
        return None;
    };
    if !felder_genau(&o, &["fassung", "server", "dienst_socket", "zustand"])
        || ganzzahl(o.get("fassung")) != Some(1)
    {
        return None;
    }
    let server = text(o.get("server"))?;
    crate::netz::Adresse::lesen(server)?;
    let pfad = |s: &str| {
        let t = text(o.get(s))?;
        (t.len() <= LAENGSTER_PFAD && !t.contains('\0') && Path::new(t).is_absolute())
            .then(|| t.to_owned())
    };
    Some(Konfiguration {
        server: server.to_owned(),
        dienst_socket: pfad("dienst_socket")?,
        zustand: pfad("zustand")?,
    })
}

/// The coupling (`kopplung.json`): the key of the assignment point, the person, the own device and the last `folge`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kopplung {
    /// The pseudonym of the coupled person.
    pub person: String,
    /// The sha256 of the own public key.
    pub geraet: String,
    /// The public key of the assignment point.
    pub server_schluessel: [u8; 32],
    /// The highest `folge` sent so far.
    pub folge: i64,
}

impl Kopplung {
    /// The bytes of `kopplung.json`, canonical.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        let wert = json!({
            "fassung": 1,
            "person": self.person,
            "geraet": self.geraet,
            "server_schluessel": schluessel_text(&self.server_schluessel),
            "folge": self.folge,
        });
        formate::kette::kanonisch(&wert)
            .map(String::into_bytes)
            .unwrap_or_default()
    }

    /// Reads `kopplung.json`; `None` for every deviation.
    #[must_use]
    pub fn lesen(bytes: &[u8]) -> Option<Kopplung> {
        let Value::Object(o) = lies_streng(bytes)? else {
            return None;
        };
        let gut = felder_genau(
            &o,
            &["fassung", "person", "geraet", "server_schluessel", "folge"],
        ) && ganzzahl(o.get("fassung")) == Some(1)
            && text(o.get("person")).is_some_and(ist_person)
            && text(o.get("geraet")).is_some_and(|g| ist_hex(g, 64));
        if !gut {
            return None;
        }
        Some(Kopplung {
            person: text(o.get("person"))?.to_owned(),
            geraet: text(o.get("geraet"))?.to_owned(),
            server_schluessel: text(o.get("server_schluessel")).and_then(schluessel_lesen)?,
            folge: ganzzahl(o.get("folge")).filter(|f| *f >= 0)?,
        })
    }
}

/// One outcome that the assignment point has not yet acknowledged, with its place in the order of sending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offen {
    /// The place in the order of sending.
    pub nr: u64,
    /// The assignment.
    pub vergabe: String,
    /// The outcome.
    pub ausgang: Ausgang,
}

/// One seen assignment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Eintrag {
    /// `ablauf_ms` of the assignment (or the own clock, when it was not readable).
    pub ablauf_ms: i64,
    /// The sha256 of the canonical start structure, once checked.
    pub start_sha256: Option<String>,
    /// The session of the service.
    pub sitzung: Option<String>,
    /// The start outcome: `gestartet` or `abgelehnt` (or `abgebrochen` as the first outcome).
    pub start: Option<&'static str>,
    /// The end outcome: `beendet`, `abgebrochen` or `abgelehnt`.
    pub ende: Option<&'static str>,
    /// True once an abort was asked for (by the assignment point or by the runner itself).
    pub abbruch: bool,
    /// The code of an abort of the runner itself, such as `runner.protokoll`.
    pub abbruch_code: Option<String>,
}

/// The whole state of the runner besides its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bestand {
    /// The coupling.
    pub kopplung: Kopplung,
    /// Every seen assignment.
    pub vergaben: BTreeMap<String, Eintrag>,
    /// The outcomes not yet acknowledged, in the order of sending.
    pub offen: Vec<Offen>,
    /// The start identifier of the service (32 hex digits) at the start of the session of an assignment, for the assignments
    /// whose start carried one (contract `runner`, addendum 16.12.2026, section 14). Stored in `vergaben.jsonl` as the optional
    /// field `dienst_start` of the line.
    pub dienst_start: BTreeMap<String, String>,
}

impl Bestand {
    /// A state without assignments.
    #[must_use]
    pub fn neu(kopplung: Kopplung) -> Bestand {
        Bestand {
            kopplung,
            vergaben: BTreeMap::new(),
            offen: Vec::new(),
            dienst_start: BTreeMap::new(),
        }
    }

    /// The next place in the order of sending.
    #[must_use]
    pub fn naechste_nr(&self) -> u64 {
        self.offen
            .iter()
            .map(|o| o.nr)
            .max()
            .map_or(1, |n| n.saturating_add(1))
    }

    /// The bytes of `vergaben.jsonl`: one canonical line per seen assignment, sorted by identifier, with its open outcomes.
    #[must_use]
    pub fn vergaben_bytes(&self) -> Vec<u8> {
        let mut aus = Vec::new();
        for (kennung, e) in &self.vergaben {
            let offen: Vec<Value> = self
                .offen
                .iter()
                .filter(|o| &o.vergabe == kennung)
                .map(|o| {
                    json!({"nr": o.nr, "ergebnis": o.ausgang.ergebnis, "code": o.ausgang.code, "sitzung": o.ausgang.sitzung})
                })
                .collect();
            let mut zeile = json!({
                "vergabe": kennung,
                "ablauf_ms": e.ablauf_ms,
                "start_sha256": e.start_sha256,
                "sitzung": e.sitzung,
                "start": e.start,
                "ende": e.ende,
                "abbruch": e.abbruch,
                "abbruch_code": e.abbruch_code,
                "offen": offen,
            });
            // The field is there only when the service gave an identifier, so a line without one stays as it was.
            if let (Some(k), Value::Object(o)) = (self.dienst_start.get(kennung), &mut zeile) {
                o.insert("dienst_start".to_owned(), Value::String(k.clone()));
            }
            if let Ok(t) = formate::kette::kanonisch(&zeile) {
                aus.extend_from_slice(t.as_bytes());
                aus.push(b'\n');
            }
        }
        aus
    }

    /// Reads `vergaben.jsonl` into this state; `None` for every deviation (the runner then stops with `runner.zustand`).
    #[must_use]
    pub fn vergaben_lesen(&mut self, bytes: &[u8]) -> Option<()> {
        let text_gesamt = std::str::from_utf8(bytes).ok()?;
        let mut vergaben = BTreeMap::new();
        let mut offen = Vec::new();
        let mut dienst_start = BTreeMap::new();
        for zeile in text_gesamt.lines().filter(|z| !z.is_empty()) {
            let Value::Object(o) = lies_streng(zeile.as_bytes())? else {
                return None;
            };
            let (kennung, e, mut o2, start) = eintrag_lesen(&o)?;
            offen.append(&mut o2);
            if let Some(k) = start {
                dienst_start.insert(kennung.clone(), k);
            }
            if vergaben.insert(kennung, e).is_some() {
                return None;
            }
        }
        offen.sort_by_key(|o: &Offen| o.nr);
        self.vergaben = vergaben;
        self.offen = offen;
        self.dienst_start = dienst_start;
        Some(())
    }
}

const FELDER_EINTRAG: [&str; 9] = [
    "vergabe",
    "ablauf_ms",
    "start_sha256",
    "sitzung",
    "start",
    "ende",
    "abbruch",
    "abbruch_code",
    "offen",
];

/// The fields of a line with the start identifier of the service: the closed form plus `dienst_start`.
const FELDER_MIT_START: [&str; 10] = [
    "vergabe",
    "ablauf_ms",
    "start_sha256",
    "sitzung",
    "start",
    "ende",
    "abbruch",
    "abbruch_code",
    "offen",
    "dienst_start",
];

fn eintrag_lesen(o: &Map<String, Value>) -> Option<(String, Eintrag, Vec<Offen>, Option<String>)> {
    let mit_start = o.contains_key("dienst_start");
    let form_ok = if mit_start {
        felder_genau(o, &FELDER_MIT_START)
    } else {
        felder_genau(o, &FELDER_EINTRAG)
    };
    if !form_ok || !zahlen_sicher(&Value::Object(o.clone())) {
        return None;
    }
    let start = if mit_start {
        Some(
            text(o.get("dienst_start"))
                .filter(|k| ist_hex(k, 32))?
                .to_owned(),
        )
    } else {
        None
    };
    let kennung = text(o.get("vergabe"))
        .filter(|v| ist_vergabe(v))?
        .to_owned();
    let null_oder = |s: &str| -> Option<Option<String>> {
        match o.get(s)? {
            Value::Null => Some(None),
            Value::String(t) => Some(Some(t.clone())),
            _ => None,
        }
    };
    let ergebnis = |s: &str| -> Option<Option<&'static str>> {
        match o.get(s)? {
            Value::Null => Some(None),
            Value::String(t) => wort(t).map(Some),
            _ => None,
        }
    };
    let sitzung = null_oder("sitzung")?;
    if sitzung.as_deref().is_some_and(|s| !ist_sitzung(s)) {
        return None;
    }
    let e = Eintrag {
        ablauf_ms: zeit(o.get("ablauf_ms"))?,
        start_sha256: null_oder("start_sha256")?,
        sitzung,
        start: ergebnis("start")?,
        ende: ergebnis("ende")?,
        abbruch: o.get("abbruch")?.as_bool()?,
        abbruch_code: null_oder("abbruch_code")?,
    };
    let mut offen = Vec::new();
    for a in o.get("offen")?.as_array()? {
        let Value::Object(a) = a else {
            return None;
        };
        if !felder_genau(a, &["nr", "ergebnis", "code", "sitzung"]) {
            return None;
        }
        let text_oder_null = |s: &str| match a.get(s) {
            Some(Value::Null) => Some(None),
            Some(Value::String(t)) => Some(Some(t.clone())),
            _ => None,
        };
        offen.push(Offen {
            nr: u64::try_from(ganzzahl(a.get("nr"))?).ok()?,
            vergabe: kennung.clone(),
            ausgang: Ausgang {
                ergebnis: wort(text(a.get("ergebnis"))?)?,
                code: text_oder_null("code")?,
                sitzung: text_oder_null("sitzung")?,
            },
        });
    }
    Some((kennung, e, offen, start))
}

/// The fixed word of an outcome.
#[must_use]
pub fn wort(t: &str) -> Option<&'static str> {
    match t {
        "abgelehnt" => Some("abgelehnt"),
        "gestartet" => Some("gestartet"),
        "beendet" => Some("beendet"),
        "abgebrochen" => Some("abgebrochen"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Bestand, Eintrag, Kopplung, Offen, konfiguration_lesen};
    use vergabe::empfang::Ausgang;

    fn kopplung() -> Kopplung {
        Kopplung {
            person: "ps_0123456789abcdef0123456789abcdef".into(),
            geraet: "ab".repeat(32),
            server_schluessel: [7; 32],
            folge: 12,
        }
    }

    #[test]
    fn the_coupling_and_the_assignments_come_back_unchanged() {
        let k = kopplung();
        assert_eq!(Kopplung::lesen(&k.bytes()), Some(k.clone()));
        let mut b = Bestand::neu(k.clone());
        b.vergaben.insert(
            "vg-1765843200000-7".into(),
            Eintrag {
                ablauf_ms: 1_765_843_260_000,
                start_sha256: Some("cd".repeat(32)),
                sitzung: Some("s-3".into()),
                start: Some("gestartet"),
                ende: None,
                abbruch: true,
                abbruch_code: Some("runner.protokoll".into()),
            },
        );
        b.vergaben.insert(
            "vg-1765843200000-8".into(),
            Eintrag {
                ablauf_ms: 5,
                ..Eintrag::default()
            },
        );
        b.offen.push(Offen {
            nr: 4,
            vergabe: "vg-1765843200000-7".into(),
            ausgang: Ausgang {
                ergebnis: "gestartet",
                code: None,
                sitzung: Some("s-3".into()),
            },
        });
        let mut c = Bestand::neu(k);
        assert_eq!(c.vergaben_lesen(&b.vergaben_bytes()), Some(()));
        assert_eq!(c, b);
        assert_eq!(c.naechste_nr(), 5);
    }

    #[test]
    fn a_line_with_a_foreign_field_or_a_double_assignment_is_refused() {
        let mut b = Bestand::neu(kopplung());
        b.vergaben.insert("vg-1-1".into(), Eintrag::default());
        let gut = b.vergaben_bytes();
        let mut doppelt = gut.clone();
        doppelt.extend_from_slice(&gut);
        assert_eq!(Bestand::neu(kopplung()).vergaben_lesen(&doppelt), None);
        let fremd = String::from_utf8(gut)
            .expect("utf8")
            .replace("\"vergabe\"", "\"x\":1,\"vergabe\"");
        assert_eq!(
            Bestand::neu(kopplung()).vergaben_lesen(fremd.as_bytes()),
            None
        );
    }

    #[test]
    fn the_configuration_has_a_closed_form() {
        let gut = br#"{"fassung":1,"server":"https://vergabe.example:8443/vergabe","dienst_socket":"/run/user/1000/werkbank/dienst.sock","zustand":"/var/lib/werkbank/nutzer/runner"}"#;
        if cfg!(unix) {
            let k = konfiguration_lesen(gut).expect("gelesen");
            assert_eq!(k.zustand, "/var/lib/werkbank/nutzer/runner");
        }
        assert_eq!(konfiguration_lesen(&gut[..gut.len() - 1]), None);
        let http = br#"{"fassung":1,"server":"http://x/","dienst_socket":"/a","zustand":"/b"}"#;
        assert_eq!(konfiguration_lesen(http), None);
        let mehr =
            br#"{"fassung":1,"server":"https://x/","dienst_socket":"/a","zustand":"/b","mehr":1}"#;
        assert_eq!(konfiguration_lesen(mehr), None);
        let relativ = br#"{"fassung":1,"server":"https://x/","dienst_socket":"a","zustand":"/b"}"#;
        assert_eq!(konfiguration_lesen(relativ), None);
    }

    #[test]
    fn the_start_identifier_of_the_service_is_stored_with_the_line_and_only_then() {
        let k = "0123456789abcdef0123456789abcdef";
        let mut b = Bestand::neu(kopplung());
        b.vergaben.insert("vg-1-1".into(), Eintrag::default());
        b.vergaben.insert("vg-1-2".into(), Eintrag::default());
        // without an identifier the line is the old one
        let alt = String::from_utf8(b.vergaben_bytes()).expect("utf8");
        assert!(!alt.contains("dienst_start"));
        b.dienst_start.insert("vg-1-2".into(), k.into());
        let neu = String::from_utf8(b.vergaben_bytes()).expect("utf8");
        assert_eq!(neu.matches("dienst_start").count(), 1);
        let mut c = Bestand::neu(kopplung());
        assert_eq!(c.vergaben_lesen(neu.as_bytes()), Some(()));
        assert_eq!(c, b);
        assert_eq!(c.dienst_start.get("vg-1-2").map(String::as_str), Some(k));
        assert_eq!(c.dienst_start.get("vg-1-1"), None);
        // a file of the old form still reads, and drops what a state held before
        c.dienst_start.insert("vg-1-1".into(), k.into());
        assert_eq!(c.vergaben_lesen(alt.as_bytes()), Some(()));
        assert!(c.dienst_start.is_empty());
    }

    #[test]
    fn a_start_identifier_of_another_form_in_a_line_is_refused() {
        let mut b = Bestand::neu(kopplung());
        b.vergaben.insert("vg-1-1".into(), Eintrag::default());
        b.dienst_start
            .insert("vg-1-1".into(), "0123456789abcdef0123456789abcdef".into());
        let gut = String::from_utf8(b.vergaben_bytes()).expect("utf8");
        for falsch in [
            "\"0123456789ABCDEF0123456789ABCDEF\"",
            "\"0123456789abcdef\"",
            "\"\"",
            "7",
            "null",
        ] {
            let schlecht = gut.replace("\"0123456789abcdef0123456789abcdef\"", falsch);
            assert_eq!(
                Bestand::neu(kopplung()).vergaben_lesen(schlecht.as_bytes()),
                None,
                "{falsch}"
            );
        }
    }
}

//! The catalogue of the pilot (contract, section 15.1) and the check of a value against it (stage 7 of 15.4, the form
//! of `leseklassen` in 15.11).

use serde_json::{Map, Value};

/// The area of a key: page B72 (`nutzer`) or page B78 (`admin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bereich {
    /// Settings of the person.
    Nutzer,
    /// Settings that only admins change.
    Admin,
}

impl Bereich {
    /// The text of the area, as `bereich` of `EinstellungSetzen` carries it.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Bereich::Nutzer => "nutzer",
            Bereich::Admin => "admin",
        }
    }
}

/// The kind of a place in the state (15.3): the company, a group or the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platz {
    /// The level `firma`.
    Firma,
    /// The level `gruppe <schluessel>`.
    Gruppe,
    /// The level of the person itself.
    Nutzer,
}

impl Platz {
    /// The text of the place as the audit line carries it in `ebene` (15.6).
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Platz::Firma => "firma",
            Platz::Gruppe => "gruppe",
            Platz::Nutzer => "nutzer",
        }
    }
}

/// The direction of a key (section 5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Richtung {
    /// A free choice: the lowest level with a value counts.
    Frei,
    /// A list per class: the intersection of all levels.
    Schnitt,
    /// A switch: `true` only if no level says `false`.
    AusStrenger,
    /// Only the company sets it.
    NurFirma,
    /// No level sets it; the default always counts.
    Fest,
    /// A list of texts: the union of all levels, without doubles (gate 5.4, decision of the orchestrator E2 on G7, 04.12.2026).
    Vereinigung,
}

/// What a list per class holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    /// Names of harnesses.
    Harness,
    /// Names of models.
    Modell,
}

/// The type of a key (column "Typ" of 15.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typ {
    /// One of the given texts.
    Wahl(&'static [&'static str]),
    /// An integer from the first to the second number.
    Ganzzahl(i64, i64),
    /// A model name (`^[A-Za-z0-9._:/@+-]{1,128}$`).
    Modell,
    /// A truth value.
    Schalter,
    /// Object: class to list of at most 16 distinct elements.
    Klassenliste(Element),
    /// The list of the limits of the effort (contract 2, block `effort`).
    Grenzen,
    /// The list of 15.11.
    Leseklassen,
    /// The block list of the gate (15.15, gate 5.4): at most 256 distinct entries after [`ist_sperreintrag`].
    Sperrliste,
    /// The MCP servers of the gate (15.15, gate 5.4): at most 64 distinct keys after [`ist_kennung`].
    Serverliste,
}

/// The default of a key, as a value without a heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vorgabe {
    /// A text.
    Text(&'static str),
    /// An integer.
    Zahl(i64),
    /// `null`.
    Null,
    /// The empty object.
    Objekt,
    /// The empty list.
    Liste,
    /// `false` ("aus").
    Aus,
}

impl Vorgabe {
    /// The default as a JSON value.
    #[must_use]
    pub fn wert(self) -> Value {
        match self {
            Vorgabe::Text(t) => Value::String(t.to_owned()),
            Vorgabe::Zahl(z) => Value::from(z),
            Vorgabe::Null => Value::Null,
            Vorgabe::Objekt => Value::Object(Map::new()),
            Vorgabe::Liste => Value::Array(Vec::new()),
            Vorgabe::Aus => Value::Bool(false),
        }
    }
}

/// One line of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eintrag {
    /// The key.
    pub schluessel: &'static str,
    /// The area.
    pub bereich: Bereich,
    /// The places on which the key may stand (column "Ebenen").
    pub ebenen: &'static [Platz],
    /// The type.
    pub typ: Typ,
    /// The default.
    pub vorgabe: Vorgabe,
    /// The direction.
    pub richtung: Richtung,
}

impl Eintrag {
    /// `true` if the key may stand on a place of this kind.
    #[must_use]
    pub fn erlaubt_auf(&self, p: Platz) -> bool {
        self.ebenen.contains(&p)
    }
}

/// The harnesses of the pilot.
pub const HARNESSES: [&str; 4] = ["claude", "copilot", "pi", "opencode"];
/// The effort values per harness, word for word from the help of the programs (contract 2, block `effort`).
pub const EFFORTS: [(&str, &[&str]); 4] = [
    ("claude", &["low", "medium", "high", "xhigh", "max"]),
    (
        "copilot",
        &["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "pi",
        &["off", "minimal", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "opencode",
        &["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    ),
];
/// Every effort value of any harness, sorted.
pub const ALLE_EFFORTS: [&str; 8] = [
    "high", "low", "max", "medium", "minimal", "none", "off", "xhigh",
];
/// Most entries of `leseklassen` (15.11).
pub const LESEKLASSEN_MAX: usize = 4096;
/// Most entries of a list per class (15.1).
pub const KLASSENLISTE_MAX: usize = 16;
/// Most entries of `gruppennamen` (3.1).
pub const GRUPPENNAMEN_MAX: usize = 256;
/// Most characters of the display name of a group (3.1).
pub const GRUPPENNAME_MAX: usize = 64;
/// Most limits of the effort (15.1).
pub const GRENZEN_MAX: usize = 64;
/// Longest deadline of a release in milliseconds, 24 h (15.1.2, as contract 2).
pub const FRIST_MAX: i64 = 86_400_000;
/// Most entries of `gate.sperrliste`, on one level and in the rule file of the gate (gate 5.4).
pub const SPERRLISTE_MAX: usize = 256;
/// Most bytes of an entry of `gate.sperrliste` (gate 5.4).
pub const SPERREINTRAG_MAX: usize = 256;
/// Most entries of `gate.mcp` (gate 5.4).
pub const SERVER_MAX: usize = 64;
/// The key of the block list of the gate (15.15).
pub const GATE_SPERRLISTE: &str = "gate.sperrliste";
/// The key of the MCP servers of the gate (15.15).
pub const GATE_MCP: &str = "gate.mcp";

const ALLE: &[Platz] = &[Platz::Firma, Platz::Gruppe, Platz::Nutzer];
const NUR_FIRMA: &[Platz] = &[Platz::Firma];

const fn e(
    schluessel: &'static str,
    bereich: Bereich,
    ebenen: &'static [Platz],
    typ: Typ,
    vorgabe: Vorgabe,
    richtung: Richtung,
) -> Eintrag {
    Eintrag {
        schluessel,
        bereich,
        ebenen,
        typ,
        vorgabe,
        richtung,
    }
}

/// The catalogue of the pilot, in the order of the table of 15.1.
pub const KATALOG: [Eintrag; 21] = [
    e(
        "aussehen.thema",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&["system", "hell", "dunkel"]),
        Vorgabe::Text("system"),
        Richtung::Frei,
    ),
    e(
        "aussehen.farbsatz",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&["grau", "blauschwarz"]),
        Vorgabe::Text("grau"),
        Richtung::Frei,
    ),
    e(
        "aussehen.terminal",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&["dunkel", "hell", "thema"]),
        Vorgabe::Text("dunkel"),
        Richtung::Frei,
    ),
    e(
        "terminal.schriftgroesse",
        Bereich::Nutzer,
        ALLE,
        Typ::Ganzzahl(9, 32),
        Vorgabe::Zahl(13),
        Richtung::Frei,
    ),
    e(
        "sitzung.harness",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&HARNESSES),
        Vorgabe::Null,
        Richtung::Frei,
    ),
    e(
        "sitzung.modell",
        Bereich::Nutzer,
        ALLE,
        Typ::Modell,
        Vorgabe::Null,
        Richtung::Frei,
    ),
    e(
        "sitzung.effort",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&ALLE_EFFORTS),
        Vorgabe::Null,
        Richtung::Frei,
    ),
    e(
        "harnesses",
        Bereich::Admin,
        ALLE,
        Typ::Klassenliste(Element::Harness),
        Vorgabe::Objekt,
        Richtung::Schnitt,
    ),
    e(
        "modelle",
        Bereich::Admin,
        ALLE,
        Typ::Klassenliste(Element::Modell),
        Vorgabe::Objekt,
        Richtung::Schnitt,
    ),
    e(
        "effort.grenzen",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Grenzen,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ),
    e(
        "optionen.copilot_ohne_rueckfrage",
        Bereich::Admin,
        ALLE,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::AusStrenger,
    ),
    e(
        "optionen.herabstufen",
        Bereich::Admin,
        ALLE,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::AusStrenger,
    ),
    e(
        "optionen.lokale_ca",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::NurFirma,
    ),
    e(
        "optionen.copilot_telemetrie",
        Bereich::Admin,
        ALLE,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::AusStrenger,
    ),
    e(
        "optionen.copilot_eingeschraenktes_token",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::NurFirma,
    ),
    e(
        "optionen.herstellerzugang",
        Bereich::Admin,
        &[],
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::Fest,
    ),
    e(
        "leseklassen",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Leseklassen,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ), // the deadlines of a release that the point reads from contract 2, block `mcp` (15.1.2)
    e(
        "aufsicht.freigabefrist_ms",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Ganzzahl(1, FRIST_MAX),
        Vorgabe::Zahl(60_000),
        Richtung::NurFirma,
    ),
    e(
        "aufsicht.einloesefrist_ms",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Ganzzahl(1, FRIST_MAX),
        Vorgabe::Zahl(300_000),
        Richtung::NurFirma,
    ), // the rule file of the gate (15.15): the union over every level, the servers only from the company
    e(
        GATE_SPERRLISTE,
        Bereich::Admin,
        ALLE,
        Typ::Sperrliste,
        Vorgabe::Liste,
        Richtung::Vereinigung,
    ),
    e(
        GATE_MCP,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Serverliste,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ),
];

/// Name of the key `leseklassen`.
pub const LESEKLASSEN: &str = "leseklassen";

/// The line of the catalogue for `schluessel`, `None` for a key that is not in it.
#[must_use]
pub fn eintrag(schluessel: &str) -> Option<&'static Eintrag> {
    KATALOG.iter().find(|e| e.schluessel == schluessel)
}

/// `true` for a model name: 1 to 128 characters from `A-Z a-z 0-9 . _ : / @ + -`.
#[must_use]
pub fn ist_modell(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/@+-".contains(&b))
}

/// `true` for a key in identifier form: `^[a-z0-9][a-z0-9._-]{0,63}$`.
#[must_use]
pub fn ist_kennung(s: &str) -> bool {
    let mut b = s.bytes();
    let Some(erstes) = b.next() else {
        return false;
    };
    s.len() <= 64
        && (erstes.is_ascii_lowercase() || erstes.is_ascii_digit())
        && b.all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || b"._-".contains(&x))
}

/// `true` for a pseudonym: `ps_` and 32 hex digits in lower case (`^ps_[0-9a-f]{32}$`).
#[must_use]
pub fn ist_pseudonym(s: &str) -> bool {
    s.strip_prefix("ps_").is_some_and(|rest| {
        rest.len() == 32
            && rest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// `true` for an entry of the block list of the gate (gate 5.4): 1 to 256 bytes of ASCII without a control character except tab
/// (`\n`, `\r` and DEL are control characters), with at least one word, that is one byte that is neither space nor tab.
#[must_use]
pub fn ist_sperreintrag(s: &str) -> bool {
    s.len() <= SPERREINTRAG_MAX
        && s.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b))
        && s.bytes().any(|b| b != b' ' && b != b'\t')
}

/// `true` if `wert` is a list of at most `max` texts, each once and each satisfying `gut`.
fn liste_gut(wert: &Value, max: usize, gut: impl Fn(&str) -> bool) -> bool {
    wert.as_array()
        .is_some_and(|l| l.len() <= max && texte_ohne_doppel(l, gut))
}

fn ist_ganzzahl_in(w: &Value, von: i64, bis: i64) -> bool {
    w.as_i64().is_some_and(|z| (von..=bis).contains(&z))
}

/// `true` if every element of `liste` is a text, every text occurs once, and every text satisfies `gut`.
fn texte_ohne_doppel(liste: &[Value], gut: impl Fn(&str) -> bool) -> bool {
    let mut gesehen: Vec<&str> = Vec::with_capacity(liste.len());
    for x in liste {
        let Some(t) = x.as_str() else {
            return false;
        };
        if !gut(t) || gesehen.contains(&t) {
            return false;
        }
        gesehen.push(t);
    }
    true
}

fn klassenliste_gut(wert: &Value, element: Element, klassen: &[String]) -> bool {
    let Some(o) = wert.as_object() else {
        return false;
    };
    o.iter().all(|(k, liste)| {
        klassen.contains(k)
            && liste.as_array().is_some_and(|l| {
                l.len() <= KLASSENLISTE_MAX
                    && texte_ohne_doppel(l, |t| match element {
                        Element::Harness => HARNESSES.contains(&t),
                        Element::Modell => ist_modell(t),
                    })
            })
    })
}

fn efforts_von(harness: &str) -> &'static [&'static str] {
    EFFORTS
        .iter()
        .find(|(h, _)| *h == harness)
        .map_or(&[], |(_, w)| w)
}

fn grenzen_gut(wert: &Value, klassen: &[String]) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if liste.len() > GRENZEN_MAX {
        return false;
    }
    let mut gesehen: Vec<(&str, Option<&str>, Option<&str>)> = Vec::with_capacity(liste.len());
    for g in liste {
        let Some(g) = g.as_object() else {
            return false;
        };
        // `vorgabe` as in contract 2 (entry `vorgabe`, stage 36); alt: only `harness`, `klasse`, `modell` and `erlaubt`
        if g.keys().any(|k| {
            !matches!(
                k.as_str(),
                "harness" | "klasse" | "modell" | "erlaubt" | "vorgabe"
            )
        }) {
            return false;
        }
        let Some(h) = g.get("harness").and_then(Value::as_str) else {
            return false;
        };
        if !HARNESSES.contains(&h) {
            return false;
        }
        let klasse = match g.get("klasse") {
            None => None,
            Some(k) => match k.as_str() {
                Some(k) if klassen.iter().any(|x| x == k) => Some(k),
                _ => return false,
            },
        };
        let modell = match g.get("modell") {
            None => None,
            Some(m) => match m.as_str() {
                Some(m) if ist_modell(m) => Some(m),
                _ => return false,
            },
        };
        let Some(erlaubt) = g.get("erlaubt").and_then(Value::as_array) else {
            return false;
        };
        let werte = efforts_von(h);
        if !(1..=werte.len()).contains(&erlaubt.len())
            || !texte_ohne_doppel(erlaubt, |t| werte.contains(&t))
        {
            return false;
        }
        // contract 2, "Vorgabe eines Starts": a value of the harness, need not stand in `erlaubt` (stage 18 of contract 1 checks it)
        if let Some(v) = g.get("vorgabe")
            && !v.as_str().is_some_and(|v| werte.contains(&v))
        {
            return false;
        }
        let schluessel = (h, klasse, modell);
        if gesehen.contains(&schluessel) {
            return false;
        }
        gesehen.push(schluessel);
    }
    true
}

/// The display names of the groups after 3.1 (stages 8, 9, 11, 14a and 14b): at most 256 entries, each key in identifier
/// form and a key of `gruppen`, each name 1 to 64 characters without a control character (U+0000 to U+001F, U+007F), no name twice
/// (the same characters, case counts).
#[must_use]
pub fn gruppennamen_gut(namen: &[(String, String)], gruppen: &[(String, Vec<String>)]) -> bool {
    if namen.len() > GRUPPENNAMEN_MAX {
        return false;
    }
    for (i, (schluessel, name)) in namen.iter().enumerate() {
        let laenge = name.chars().count();
        if !ist_kennung(schluessel)
            || !gruppen.iter().any(|(g, _)| g == schluessel)
            || !(1..=GRUPPENNAME_MAX).contains(&laenge)
            || name.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}')
            || namen[..i].iter().any(|(_, n)| n == name)
        {
            return false;
        }
    }
    true
}

/// The form of `leseklassen` with pseudonyms (15.11): at most 4096 objects with exactly `ebene`, `wer` and `klasse`
/// as texts; `ebene` `gruppe` with a key of `gruppen`, `ebene` `nutzer` with a pseudonym; `klasse` byte for byte in
/// `klassen`; each pair of `ebene` and `wer` once.
#[must_use]
pub fn leseklassen_gut(
    wert: &Value,
    klassen: &[String],
    gruppen: &[(String, Vec<String>)],
) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if liste.len() > LESEKLASSEN_MAX {
        return false;
    }
    let mut paare: Vec<(&str, &str)> = Vec::with_capacity(liste.len());
    for x in liste {
        let Some(x) = x.as_object() else {
            return false;
        };
        if x.len() != 3 {
            return false;
        }
        let (Some(ebene), Some(wer), Some(klasse)) = (
            x.get("ebene").and_then(Value::as_str),
            x.get("wer").and_then(Value::as_str),
            x.get("klasse").and_then(Value::as_str),
        ) else {
            return false;
        };
        let wer_gut = match ebene {
            "gruppe" => ist_kennung(wer) && gruppen.iter().any(|(g, _)| g == wer),
            "nutzer" => ist_pseudonym(wer),
            _ => false,
        };
        if !wer_gut || !klassen.iter().any(|k| k == klasse) || paare.contains(&(ebene, wer)) {
            return false;
        }
        paare.push((ebene, wer));
    }
    true
}

/// `true` if `wert` (not `null`) has type, values and limits of the line `e` (stage 7 of 15.4).
#[must_use]
pub fn wert_gueltig(
    e: &Eintrag,
    wert: &Value,
    klassen: &[String],
    gruppen: &[(String, Vec<String>)],
) -> bool {
    match e.typ {
        Typ::Wahl(werte) => wert.as_str().is_some_and(|t| werte.contains(&t)),
        Typ::Ganzzahl(von, bis) => ist_ganzzahl_in(wert, von, bis),
        Typ::Modell => wert.as_str().is_some_and(ist_modell),
        Typ::Schalter => wert.is_boolean(),
        Typ::Klassenliste(element) => klassenliste_gut(wert, element, klassen),
        Typ::Grenzen => grenzen_gut(wert, klassen),
        Typ::Leseklassen => leseklassen_gut(wert, klassen, gruppen),
        Typ::Sperrliste => liste_gut(wert, SPERRLISTE_MAX, ist_sperreintrag),
        Typ::Serverliste => liste_gut(wert, SERVER_MAX, ist_kennung),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn klassen() -> Vec<String> {
        ["oeffentlich", "intern", "kundendaten"]
            .map(String::from)
            .to_vec()
    }

    fn gruppen() -> Vec<(String, Vec<String>)> {
        vec![("g-eins".to_owned(), vec![])]
    }

    fn gueltig(schluessel: &str, w: &Value) -> bool {
        wert_gueltig(eintrag(schluessel).expect("key"), w, &klassen(), &gruppen())
    }

    #[test]
    fn katalog_wie_15_1() {
        let namen: Vec<&str> = KATALOG.iter().map(|e| e.schluessel).collect();
        assert_eq!(namen.len(), 21);
        assert!(eintrag("admins").is_none());
        assert_eq!(Bereich::Nutzer.text(), "nutzer");
        assert_eq!(Bereich::Admin.text(), "admin");
        assert_eq!(
            [Platz::Firma, Platz::Gruppe, Platz::Nutzer].map(Platz::text),
            ["firma", "gruppe", "nutzer"]
        );
        let mut alle: Vec<&str> = EFFORTS
            .iter()
            .flat_map(|(_, w)| w.iter().copied())
            .collect();
        alle.sort_unstable();
        alle.dedup();
        assert_eq!(alle, ALLE_EFFORTS);
        assert_eq!(HARNESSES, ["claude", "copilot", "pi", "opencode"]);
        assert_eq!(
            efforts_von("opencode"),
            ["none", "minimal", "low", "medium", "high", "xhigh", "max"]
        );
        assert_eq!(Vorgabe::Zahl(13).wert(), json!(13));
        assert_eq!(Vorgabe::Objekt.wert(), json!({}));
    }

    #[test]
    fn formen() {
        for gut in ["a", "A.b_c:d/e@f+g-h0", &"x".repeat(128)] {
            assert!(ist_modell(gut), "{gut}");
        }
        for schlecht in ["", "a b", "ä", &"x".repeat(129), "a\n"] {
            assert!(!ist_modell(schlecht), "{schlecht:?}");
        }
        for gut in ["g", "0", "g-eins.zwei_3", &"g".repeat(64)] {
            assert!(ist_kennung(gut), "{gut}");
        }
        for schlecht in [
            "",
            "-g",
            ".g",
            "_g",
            "G",
            "g eins",
            &"g".repeat(65),
            "g\n",
            "g/x",
        ] {
            assert!(!ist_kennung(schlecht), "{schlecht:?}");
        }
        assert!(ist_pseudonym("ps_0123456789abcdef0123456789abcdef"));
        for schlecht in [
            "ps_0123456789abcdef0123456789abcde",
            "ps_0123456789abcdef0123456789abcdef0",
            "ps_0123456789ABCDEF0123456789abcdef",
            "ps_0123456789abcdef0123456789abcdeg",
            "px_0123456789abcdef0123456789abcdef",
            "konto-beispiel",
        ] {
            assert!(!ist_pseudonym(schlecht), "{schlecht}");
        }
    }

    #[test]
    fn werte() {
        assert!(gueltig("terminal.schriftgroesse", &json!(9)));
        assert!(gueltig("terminal.schriftgroesse", &json!(32)));
        for w in [json!(8), json!(33), json!(13.0), json!("13"), json!(true)] {
            assert!(!gueltig("terminal.schriftgroesse", &w), "{w}");
        }
        assert!(gueltig("sitzung.effort", &json!("none")));
        assert!(!gueltig("sitzung.effort", &json!("ultra")));
        assert!(gueltig("optionen.herabstufen", &json!(false)));
        assert!(!gueltig("optionen.herabstufen", &json!(0)));
        assert!(gueltig("harnesses", &json!({"intern": ["pi", "claude"]})));
        for w in [
            json!({"geheim": ["pi"]}),
            json!({"intern": ["pi", "pi"]}),
            json!({"intern": ["vi"]}),
            json!({"intern": "pi"}),
            json!(["pi"]),
            json!({"intern": [1]}),
        ] {
            assert!(!gueltig("harnesses", &w), "{w}");
        }
        let siebzehn: Vec<String> = (0..17).map(|i| format!("m{i}")).collect();
        assert!(gueltig("modelle", &json!({"intern": siebzehn[..16]})));
        assert!(!gueltig("modelle", &json!({"intern": siebzehn})));
        assert!(!gueltig("modelle", &json!({"intern": ["a b"]})));
    }

    #[test]
    fn fristen() {
        for (k, vorgabe) in [
            ("aufsicht.freigabefrist_ms", 60_000),
            ("aufsicht.einloesefrist_ms", 300_000),
        ] {
            let x = eintrag(k).expect("key");
            assert_eq!(x.bereich, Bereich::Admin, "{k}");
            assert_eq!(x.richtung, Richtung::NurFirma, "{k}");
            assert!(x.erlaubt_auf(Platz::Firma), "{k}");
            assert!(!x.erlaubt_auf(Platz::Gruppe), "{k}");
            assert!(!x.erlaubt_auf(Platz::Nutzer), "{k}");
            assert_eq!(x.vorgabe.wert(), json!(vorgabe), "{k}");
            assert!(gueltig(k, &json!(1)), "{k}");
            assert!(gueltig(k, &json!(86_400_000)), "{k}");
            for w in [
                json!(0),
                json!(86_400_001),
                json!(-1),
                json!(60_000.0),
                json!("60000"),
                json!(null),
            ] {
                assert!(!gueltig(k, &w), "{k} {w}");
            }
        }
    }

    #[test]
    fn grenzen() {
        let g = |w: Value| gueltig("effort.grenzen", &w);
        assert!(g(json!([
            {"harness": "copilot", "erlaubt": ["low"]},
            {"harness": "copilot", "klasse": "intern", "erlaubt": ["none"]},
            {"harness": "pi", "modell": "qwen3:8b", "erlaubt": ["off", "low"]},
            {"harness": "claude", "erlaubt": ["low", "medium", "high", "xhigh", "max"]}
        ])));
        for w in [
            json!({}),
            json!([1]),
            json!([{"harness": "copilot"}]),
            json!([{"erlaubt": ["low"]}]),
            json!([{"harness": "vi", "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "erlaubt": ["none"]}]),
            json!([{"harness": "claude", "erlaubt": []}]),
            json!([{"harness": "claude", "erlaubt": ["low", "low"]}]),
            json!([{"harness": "claude", "erlaubt": "low"}]),
            json!([{"harness": "claude", "klasse": "geheim", "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "klasse": 1, "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "modell": "a b", "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "modell": 1, "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "erlaubt": ["low"], "route": "r"}]),
            json!([{"harness": "claude", "erlaubt": ["low"]}, {"harness": "claude", "erlaubt": ["max"]}]),
        ] {
            assert!(!g(w.clone()), "{w}");
        }
        // contract 2, entry `vorgabe`: optional, a value of the harness, need not stand in `erlaubt`
        assert!(g(json!([
            {"harness": "copilot", "erlaubt": ["none", "low"], "vorgabe": "none"},
            {"harness": "claude", "erlaubt": ["low"], "vorgabe": "max"},
            {"harness": "pi", "erlaubt": ["off"], "vorgabe": "off"}
        ])));
        for w in [
            json!([{"harness": "claude", "erlaubt": ["low"], "vorgabe": "none"}]),
            json!([{"harness": "pi", "erlaubt": ["off"], "vorgabe": "none"}]),
            json!([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": "ultra"}]),
            json!([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": null}]),
            json!([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": 1}]),
            json!([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": ["low"]}]),
        ] {
            assert!(!g(w.clone()), "{w}");
        }
        let viele: Vec<Value> = (0..65)
            .map(|i| json!({"harness": "pi", "modell": format!("m{i}"), "erlaubt": ["off"]}))
            .collect();
        assert!(g(Value::Array(viele[..64].to_vec())));
        assert!(!g(Value::Array(viele)));
    }

    #[test]
    fn opencode_ist_ein_harness_des_katalogs() {
        assert!(gueltig("harnesses", &json!({"intern": ["opencode", "pi"]})));
        assert!(gueltig(
            "effort.grenzen",
            &json!([
                {"harness": "opencode", "erlaubt": ["none", "minimal", "low", "medium", "high", "xhigh", "max"]},
                {"harness": "opencode", "klasse": "intern", "erlaubt": ["none"]},
                {"harness": "opencode", "modell": "qwen3:8b", "erlaubt": ["low"]}
            ])
        ));
        // `off` is a value of pi, `ultra` of no harness
        for w in [
            json!([{"harness": "opencode", "erlaubt": ["off"]}]),
            json!([{"harness": "opencode", "erlaubt": ["ultra"]}]),
            json!([{"harness": "opencode", "erlaubt": ["none"]}, {"harness": "opencode", "erlaubt": ["low"]}]),
        ] {
            assert!(!gueltig("effort.grenzen", &w), "{w}");
        }
        assert!(!gueltig(
            "harnesses",
            &json!({"intern": ["opencode", "opencode"]})
        ));
    }

    #[test]
    fn gruppennamen() {
        let gruppen = vec![("g-eins".to_owned(), vec![]), ("g-zwei".to_owned(), vec![])];
        let n = |l: &[(&str, &str)]| -> Vec<(String, String)> {
            l.iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()
        };
        assert!(gruppennamen_gut(&[], &gruppen));
        assert!(gruppennamen_gut(
            &n(&[("g-eins", "Gruppe Entwicklung"), ("g-zwei", "Vertrieb")]),
            &gruppen
        ));
        // exactly 64 characters count by characters, not by bytes
        assert!(gruppennamen_gut(
            &n(&[("g-eins", &"\u{e4}".repeat(64))]),
            &gruppen
        ));
        assert!(gruppennamen_gut(&n(&[("g-eins", "\u{80}")]), &gruppen));
        for schlecht in [
            n(&[("g-drei", "Es gibt sie nicht")]),
            n(&[("G Eins", "Entwicklung")]),
            n(&[("g-eins", "")]),
            n(&[("g-eins", &"x".repeat(65))]),
            n(&[("g-eins", &"\u{e4}".repeat(65))]),
            n(&[("g-eins", "Ent\nwicklung")]),
            n(&[("g-eins", "Ent\u{1f}wicklung")]),
            n(&[("g-eins", "Ent\u{7f}wicklung")]),
            n(&[("g-eins", "Vertrieb"), ("g-zwei", "Vertrieb")]),
        ] {
            assert!(!gruppennamen_gut(&schlecht, &gruppen), "{schlecht:?}");
        }
        // case counts: two names that differ only in case are two names
        assert!(gruppennamen_gut(
            &n(&[("g-eins", "Vertrieb"), ("g-zwei", "vertrieb")]),
            &gruppen
        ));
        // the limit of 256 entries comes before the check of each entry
        let viele: Vec<(String, String)> = (0..257)
            .map(|i| (format!("g-{i}"), format!("n{i}")))
            .collect();
        let alle: Vec<(String, Vec<String>)> =
            viele.iter().map(|(g, _)| (g.clone(), vec![])).collect();
        assert!(gruppennamen_gut(&viele[..256], &alle));
        assert!(!gruppennamen_gut(&viele, &alle));
    }

    #[test]
    fn gate_zeilen() {
        let s = eintrag(GATE_SPERRLISTE).expect("key");
        assert_eq!(
            (s.bereich, s.richtung, s.vorgabe.wert()),
            (Bereich::Admin, Richtung::Vereinigung, json!([]))
        );
        assert!(
            [Platz::Firma, Platz::Gruppe, Platz::Nutzer]
                .iter()
                .all(|p| s.erlaubt_auf(*p))
        );
        let m = eintrag(GATE_MCP).expect("key");
        assert_eq!(
            (m.bereich, m.richtung, m.vorgabe.wert()),
            (Bereich::Admin, Richtung::NurFirma, json!([]))
        );
        assert!(m.erlaubt_auf(Platz::Firma));
        assert!(!m.erlaubt_auf(Platz::Gruppe) && !m.erlaubt_auf(Platz::Nutzer));
        // no key switches the gate off or loosens it (gate 5.4, A02)
        for k in ["gate.aus", "gate.erlauben", "gate", "gate.regeln"] {
            assert!(eintrag(k).is_none(), "{k}");
        }
    }

    #[test]
    fn sperreintraege() {
        for gut in [
            "sudo",
            "git push",
            "git  push",
            "git\tpush",
            " a",
            "~",
            "!",
            "echo \"x\" \\",
            &"a".repeat(256),
        ] {
            assert!(ist_sperreintrag(gut), "{gut:?}");
        }
        for schlecht in [
            "",
            " ",
            "\t",
            " \t ",
            "a\nb",
            "a\rb",
            "a\u{1}",
            "a\u{1f}",
            "a\u{7f}",
            "sud\u{f6}",
            "a\u{80}",
            &"a".repeat(257),
        ] {
            assert!(!ist_sperreintrag(schlecht), "{schlecht:?}");
        }
    }

    #[test]
    fn gate_listen() {
        let s = |w: Value| gueltig(GATE_SPERRLISTE, &w);
        assert!(s(json!([])));
        assert!(s(json!(["git push", "git  push", "sudo"])));
        for w in [
            json!(null),
            json!("sudo"),
            json!({"sudo": true}),
            json!([1]),
            json!([null]),
            json!([""]),
            json!(["  "]),
            json!(["a\nb"]),
            json!(["sud\u{f6}"]),
            json!(["sudo", "sudo"]),
        ] {
            assert!(!s(w.clone()), "{w}");
        }
        let viele: Vec<String> = (0..=SPERRLISTE_MAX).map(|i| format!("b{i}")).collect();
        assert!(s(json!(viele[..SPERRLISTE_MAX])));
        assert!(!s(json!(viele)));
        let m = |w: Value| gueltig(GATE_MCP, &w);
        assert!(m(json!([])));
        assert!(m(json!(["tickets", "wiki", "0.a_b-c"])));
        for w in [
            json!(null),
            json!("tickets"),
            json!(["Tickets"]),
            json!(["-a"]),
            json!([&"a".repeat(65)]),
            json!(["tickets", "tickets"]),
            json!([1]),
        ] {
            assert!(!m(w.clone()), "{w}");
        }
        let server: Vec<String> = (0..=SERVER_MAX).map(|i| format!("s{i}")).collect();
        assert!(m(json!(server[..SERVER_MAX])));
        assert!(!m(json!(server)));
    }

    #[test]
    fn leseklassen() {
        let p = "ps_00000000000000000000000000000c01";
        let l = |w: Value| gueltig(LESEKLASSEN, &w);
        assert!(l(json!([])));
        assert!(l(json!([
            {"ebene": "gruppe", "wer": "g-eins", "klasse": "intern"},
            {"ebene": "nutzer", "wer": p, "klasse": "oeffentlich"}
        ])));
        for w in [
            json!(null),
            json!({}),
            json!([null]),
            json!([{"ebene": "gruppe", "wer": "g-zwei", "klasse": "intern"}]),
            json!([{"ebene": "nutzer", "wer": "konto-beispiel", "klasse": "intern"}]),
            json!([{"ebene": "rolle", "wer": p, "klasse": "intern"}]),
            json!([{"ebene": "nutzer", "wer": p, "klasse": "Intern"}]),
            json!([{"ebene": "nutzer", "wer": p}]),
            json!([{"ebene": "nutzer", "wer": p, "klasse": "intern", "kunden": []}]),
            json!([{"ebene": "nutzer", "wer": p, "klasse": null}]),
            json!([{"ebene": "nutzer", "wer": p, "klasse": "intern"}, {"ebene": "nutzer", "wer": p, "klasse": "intern"}]),
        ] {
            assert!(!l(w.clone()), "{w}");
        }
    }
}

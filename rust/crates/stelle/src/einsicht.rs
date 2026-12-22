//! The look into the audit chain (contract 6, version 2, section 4.6; A102, A103): the roles of the company file, the rule,
//! the purposes and the deadline of the company, and the requests of a look with their states.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

/// A role of the company file (contract 2, version 3, field `rollen`; finding B09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rolle {
    /// `admin`.
    Admin,
    /// `einsicht`: may see the chain.
    Einsicht,
}

/// The roles per pseudonym. Empty is the safe state: nobody has a role, so nobody sees the chain (fail closed).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rollen(BTreeMap<String, BTreeSet<Rolle>>);

impl Rollen {
    /// No role for anybody.
    #[must_use]
    pub fn keine() -> Self {
        Self::default()
    }

    /// The roles of `rollen` of a checked settings file (contract 2, version 3). Empty for a file without the field.
    #[must_use]
    pub fn aus_einstellungen(datei: &::einstellungen::Einstellungen) -> Self {
        let mut aus = BTreeMap::new();
        for z in datei.rollen() {
            // A role this crate does not know grants nothing (fail closed).
            let rollen: BTreeSet<Rolle> = z
                .rollen()
                .iter()
                .filter_map(|r| match r {
                    ::einstellungen::Rolle::Admin => Some(Rolle::Admin),
                    ::einstellungen::Rolle::Einsicht => Some(Rolle::Einsicht),
                    _ => None,
                })
                .collect();
            aus.insert(z.pseudonym().to_owned(), rollen);
        }
        Self(aus)
    }

    /// The roles of an object `pseudonym -> ["admin" | "einsicht", …]` (the field `einstellungen.rollen` of the visible cases).
    /// `None` when a value has another form.
    #[must_use]
    pub fn aus_wert(wert: &Value) -> Option<Self> {
        let mut aus = BTreeMap::new();
        for (p, liste) in wert.as_object()? {
            if !crate::form::pseudonym(p) {
                return None;
            }
            let mut rollen = BTreeSet::new();
            for r in liste.as_array()? {
                rollen.insert(match r.as_str()? {
                    "admin" => Rolle::Admin,
                    "einsicht" => Rolle::Einsicht,
                    _ => return None,
                });
            }
            aus.insert(p.clone(), rollen);
        }
        Some(Self(aus))
    }

    /// True if the person holds one of the roles.
    #[must_use]
    pub fn hat(&self, pseudonym: &str, rollen: &[Rolle]) -> bool {
        self.0
            .get(pseudonym)
            .is_some_and(|eigene| rollen.iter().any(|r| eigene.contains(r)))
    }

    /// The number of persons with a role.
    #[must_use]
    pub fn anzahl(&self) -> usize {
        self.0.len()
    }
}

/// Who may see the chain (`einsicht.regel`; contract 6 version 2, section 2; regelebenen 15.1.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Einsichtregel {
    /// Nobody.
    Niemand,
    /// A person with the role `einsicht`.
    Rolle,
    /// A person with the role `einsicht`, a purpose of the list and the confirmation of a second person (the default).
    RolleVierAugen,
}

impl Einsichtregel {
    /// The rule of its text, `None` for any other text.
    #[must_use]
    pub fn aus_text(text: &str) -> Option<Self> {
        match text {
            "niemand" => Some(Self::Niemand),
            "rolle" => Some(Self::Rolle),
            "rolle-vier-augen" => Some(Self::RolleVierAugen),
            _ => None,
        }
    }

    /// The text of the rule.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Niemand => "niemand",
            Self::Rolle => "rolle",
            Self::RolleVierAugen => "rolle-vier-augen",
        }
    }
}

/// The settings of the company for a look into the chain (regelebenen 15.1.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EinsichtRegeln {
    /// `einsicht.regel`.
    pub regel: Einsichtregel,
    /// `einsicht.zwecke`: keys, never free text.
    pub zwecke: Vec<String>,
    /// `einsicht.antrag_frist_ms`: the deadline of a request and of the pick-up.
    pub antrag_frist_ms: i64,
}

impl Default for EinsichtRegeln {
    /// The defaults of the contract: `rolle-vier-augen`, the three purposes and 600 000 ms.
    fn default() -> Self {
        use regelebenen::katalog::{
            EINSICHT_ANTRAG_FRIST_VORGABE, EINSICHT_REGEL_VORGABE, EINSICHT_ZWECKE_VORGABE,
        };
        Self {
            regel: Einsichtregel::aus_text(EINSICHT_REGEL_VORGABE)
                .unwrap_or(Einsichtregel::RolleVierAugen),
            zwecke: EINSICHT_ZWECKE_VORGABE
                .iter()
                .map(|z| (*z).to_owned())
                .collect(),
            antrag_frist_ms: EINSICHT_ANTRAG_FRIST_VORGABE,
        }
    }
}

impl EinsichtRegeln {
    /// The settings from `werte` of the company default (regelebenen 15.1.4). A key that is missing or whose value does not have
    /// the form of its line in the catalogue keeps its default.
    #[must_use]
    pub fn aus_werten(werte: &Map<String, Value>) -> Self {
        use regelebenen::katalog::{
            EINSICHT_ANTRAG_FRIST, EINSICHT_REGEL, EINSICHT_ZWECKE, eintrag, wert_der_form,
        };
        let gut = |k: &str| {
            werte
                .get(k)
                .filter(|w| eintrag(k).is_some_and(|e| wert_der_form(e, w)))
        };
        let mut r = Self::default();
        if let Some(regel) = gut(EINSICHT_REGEL)
            .and_then(Value::as_str)
            .and_then(Einsichtregel::aus_text)
        {
            r.regel = regel;
        }
        if let Some(zwecke) = gut(EINSICHT_ZWECKE).and_then(Value::as_array) {
            r.zwecke = zwecke
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        }
        if let Some(frist) = gut(EINSICHT_ANTRAG_FRIST).and_then(Value::as_i64) {
            r.antrag_frist_ms = frist;
        }
        r
    }
}

/// The state of a request of a look (section 4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Antragszustand {
    /// Waiting for the second person.
    Offen,
    /// Confirmed; waiting for the pick-up by the requester.
    Bestaetigt,
    /// Nobody confirmed in time (end).
    Abgelaufen,
    /// Nobody picked up in time (end).
    Verfallen,
    /// Picked up (end).
    Abgeholt,
}

impl Antragszustand {
    /// The fixed text of the state.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Offen => "offen",
            Self::Bestaetigt => "bestaetigt",
            Self::Abgelaufen => "abgelaufen",
            Self::Verfallen => "verfallen",
            Self::Abgeholt => "abgeholt",
        }
    }
}

/// A request of a look: who, what, why, and the second person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Antrag {
    pub(crate) antragsteller: String,
    pub(crate) quelle: String,
    pub(crate) monat: String,
    pub(crate) zweck: Option<String>,
    pub(crate) zweiter: Option<String>,
    pub(crate) zustand: Antragszustand,
    /// The end of the running deadline: of the confirmation while open, of the pick-up once confirmed.
    pub(crate) bis: i64,
}

impl Antrag {
    /// The content that `antrag.offene` shows and the challenge of `antrag.bestaetigen` binds (section 4.6 and 5): kind,
    /// source, month and purpose, never the lines.
    pub(crate) fn inhalt(&self) -> Value {
        json!({
            "antragsteller": self.antragsteller, "art": "einsicht", "monat": self.monat, "quelle": self.quelle,
            "zweck": self.zweck,
        })
    }
}

/// One entry of the answer of `antrag.offene` (section 4.6, uniform lists I2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AntragEintrag {
    /// The identifier `an-<laden_ms>-<n>`.
    pub antrag: String,
    /// `einsicht` or `pflicht` (version 2, section 4).
    pub art: &'static str,
    /// The pseudonym of the requester.
    pub antragsteller: String,
    /// End of the deadline.
    pub frist_bis_ms: i64,
    /// The content (a look: kind, source, month, purpose; a duty: kind, duty, value).
    pub inhalt: Value,
    /// sha256 over RFC 8785 of the content.
    pub inhalt_sha256: String,
}

impl AntragEintrag {
    /// The entry as JSON value.
    #[must_use]
    pub fn json(&self) -> Value {
        json!({
            "antrag": self.antrag, "antragsteller": self.antragsteller, "art": self.art, "erste_freigabe": null,
            "frist_bis_ms": self.frist_bis_ms, "inhalt": self.inhalt, "inhalt_sha256": self.inhalt_sha256,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_defaults_are_those_of_the_contract() {
        let r = EinsichtRegeln::default();
        assert_eq!(r.regel, Einsichtregel::RolleVierAugen);
        assert_eq!(r.zwecke, ["pruefung", "vorfall", "auskunft"]);
        assert_eq!(r.antrag_frist_ms, 600_000);
        assert_eq!(EinsichtRegeln::aus_werten(&Map::new()), r);
    }

    #[test]
    fn a_value_out_of_form_keeps_the_default_of_its_key() {
        let werte = json!({
            "einsicht.regel": "rolle", "einsicht.zwecke": ["vorfall"], "einsicht.antrag_frist_ms": 60_000,
        });
        let r = EinsichtRegeln::aus_werten(werte.as_object().expect("map"));
        assert_eq!(r.regel, Einsichtregel::Rolle);
        assert_eq!(r.zwecke, ["vorfall"]);
        assert_eq!(r.antrag_frist_ms, 60_000);
        let schlecht = json!({
            "einsicht.regel": "alle", "einsicht.zwecke": [], "einsicht.antrag_frist_ms": 0,
        });
        let r = EinsichtRegeln::aus_werten(schlecht.as_object().expect("map"));
        assert_eq!(r, EinsichtRegeln::default());
        for (k, w) in [
            ("einsicht.regel", json!("Rolle")),
            ("einsicht.zwecke", json!(["frei text"])),
            ("einsicht.antrag_frist_ms", json!(86_400_001)),
        ] {
            let mut m = Map::new();
            m.insert(k.to_owned(), w);
            assert_eq!(
                EinsichtRegeln::aus_werten(&m),
                EinsichtRegeln::default(),
                "{k}"
            );
        }
    }

    #[test]
    fn roles_of_the_cases_and_their_form() {
        let r = Rollen::aus_wert(&json!({
            "ps_00000000000000000000000000000b01": ["admin"],
            "ps_00000000000000000000000000000e01": ["einsicht", "admin"],
        }))
        .expect("roles");
        assert_eq!(r.anzahl(), 2);
        assert!(r.hat("ps_00000000000000000000000000000e01", &[Rolle::Einsicht]));
        assert!(!r.hat("ps_00000000000000000000000000000b01", &[Rolle::Einsicht]));
        assert!(r.hat(
            "ps_00000000000000000000000000000b01",
            &[Rolle::Einsicht, Rolle::Admin]
        ));
        assert!(!r.hat("ps_00000000000000000000000000000c01", &[Rolle::Admin]));
        assert!(!Rollen::keine().hat("ps_00000000000000000000000000000b01", &[Rolle::Admin]));
        for schlecht in [
            json!([]),
            json!({"konto": ["admin"]}),
            json!({"ps_00000000000000000000000000000b01": ["chef"]}),
            json!({"ps_00000000000000000000000000000b01": "admin"}),
        ] {
            assert!(Rollen::aus_wert(&schlecht).is_none(), "{schlecht}");
        }
    }
}

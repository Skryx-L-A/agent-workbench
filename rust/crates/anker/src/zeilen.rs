//! The lines of the chain (section 13, proposal for contract 5). The chain writer of the platform adds `fassung`,
//! `vorher` and `zeit`; the core only says which line and with which fields.

use serde_json::{Value, json};

use crate::codes::Code;

/// Who confirmed (section 6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handelnd {
    /// The orchestrator account, measured at the endpoint.
    Orchestrator,
    /// A human with a device proof.
    Mensch,
}

impl Handelnd {
    /// The name in the line.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Handelnd::Orchestrator => "orchestrator",
            Handelnd::Mensch => "mensch",
        }
    }
}

/// Where a rejection happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stelle {
    /// The anchor service.
    Dienst,
    /// The rollout.
    Ausroller,
}

/// One line of the chain.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    missing_docs,
    reason = "the fields are named like the fields of section 13"
)]
pub enum Zeile {
    /// `kern.bestaetigt`, written by the service.
    Bestaetigt {
        aktion: String,
        begruendung_sha256: String,
        handelnd: Handelnd,
        kennung: String,
        kern_fassung: u64,
        paket_sha256: String,
        person: Option<String>,
        quelle: String,
    },
    /// `kern.ausgerollt`, written by the rollout.
    Ausgerollt {
        aktion: String,
        alt_paket_sha256: String,
        kennung: String,
        kern_fassung: u64,
        paket_sha256: String,
    },
    /// `kern.abgelehnt`, written by the service or the rollout.
    Abgelehnt {
        code: Code,
        kennung: Option<String>,
        stelle: Stelle,
        vorgang: String,
    },
}

impl Zeile {
    /// The name of the kind of line.
    #[must_use]
    pub fn art(&self) -> &'static str {
        match self {
            Zeile::Bestaetigt { .. } => "kern.bestaetigt",
            Zeile::Ausgerollt { .. } => "kern.ausgerollt",
            Zeile::Abgelehnt { .. } => "kern.abgelehnt",
        }
    }

    /// `aktionsname[:code]`, the short form of the cases (section 11.1).
    #[must_use]
    pub fn kurz(&self) -> String {
        match self {
            Zeile::Abgelehnt { code, .. } => format!("{}:{}", self.art(), code.text()),
            _ => self.art().to_owned(),
        }
    }

    /// The fields of the line besides `fassung`, `vorher` and `zeit`.
    #[must_use]
    pub fn felder(&self) -> Value {
        match self {
            Zeile::Bestaetigt {
                aktion,
                begruendung_sha256,
                handelnd,
                kennung,
                kern_fassung,
                paket_sha256,
                person,
                quelle,
            } => json!({
                "aktionsname": self.art(), "aktion": aktion, "begruendung_sha256": begruendung_sha256,
                "ergebnis": "bestaetigt", "handelnd": handelnd.text(), "kennung": kennung,
                "kern_fassung": kern_fassung, "paket_sha256": paket_sha256, "person": person, "quelle": quelle
            }),
            Zeile::Ausgerollt {
                aktion,
                alt_paket_sha256,
                kennung,
                kern_fassung,
                paket_sha256,
            } => json!({
                "aktionsname": self.art(), "aktion": aktion, "alt_paket_sha256": alt_paket_sha256,
                "ergebnis": "ausgerollt", "kennung": kennung, "kern_fassung": kern_fassung,
                "paket_sha256": paket_sha256
            }),
            Zeile::Abgelehnt {
                code,
                kennung,
                stelle,
                vorgang,
            } => json!({
                "aktionsname": self.art(), "code": code.text(), "ergebnis": "abgelehnt", "kennung": kennung,
                "stelle": match stelle { Stelle::Dienst => "dienst", Stelle::Ausroller => "ausroller" },
                "vorgang": vorgang
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Handelnd, Stelle, Zeile};
    use crate::codes::Code;
    use serde_json::json;

    #[test]
    fn fields_of_the_three_kinds() {
        let b = Zeile::Bestaetigt {
            aktion: "ausrollen".into(),
            begruendung_sha256: "b".into(),
            handelnd: Handelnd::Mensch,
            kennung: "as-1-1".into(),
            kern_fassung: 42,
            paket_sha256: "p".into(),
            person: Some("ps_x".into()),
            quelle: "q".into(),
        };
        assert_eq!(b.kurz(), "kern.bestaetigt");
        assert_eq!(
            b.felder(),
            json!({"aktionsname": "kern.bestaetigt", "aktion": "ausrollen", "begruendung_sha256": "b",
                   "ergebnis": "bestaetigt", "handelnd": "mensch", "kennung": "as-1-1", "kern_fassung": 42,
                   "paket_sha256": "p", "person": "ps_x", "quelle": "q"})
        );
        assert_eq!(Handelnd::Orchestrator.text(), "orchestrator");
        let a = Zeile::Ausgerollt {
            aktion: "zurueck".into(),
            alt_paket_sha256: "a".into(),
            kennung: "k".into(),
            kern_fassung: 40,
            paket_sha256: "p".into(),
        };
        assert_eq!(
            a.felder(),
            json!({"aktionsname": "kern.ausgerollt", "aktion": "zurueck", "alt_paket_sha256": "a",
                   "ergebnis": "ausgerollt", "kennung": "k", "kern_fassung": 40, "paket_sha256": "p"})
        );
        for (stelle, text) in [(Stelle::Dienst, "dienst"), (Stelle::Ausroller, "ausroller")] {
            let z = Zeile::Abgelehnt {
                code: Code::Gesperrt,
                kennung: None,
                stelle,
                vorgang: "ausrollen".into(),
            };
            assert_eq!(z.kurz(), "kern.abgelehnt:anker.gesperrt");
            assert_eq!(
                z.felder(),
                json!({"aktionsname": "kern.abgelehnt", "code": "anker.gesperrt", "ergebnis": "abgelehnt",
                       "kennung": null, "stelle": text, "vorgang": "ausrollen"})
            );
        }
    }
}

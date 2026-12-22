//! The access of the maker (contract 6, version 2, sections 3.1 and 4.1; A11): the case of the company, the longest deadline,
//! the roles that grant and end, and the accesses with their states.
//!
//! The default is the case `kein`: no access at all (fail closed). That is also the decision of the company for the pilot.
//! The shell sets no other rules in this build, so in the product every grant ends with
//! `stelle.hersteller_aus`; the core still knows the cases `befristet` and `dauerhaft`, the bounds of the same rule.

use crate::einsicht::Rolle;

/// The longest deadline the settings allow (version 2, section 2, `hersteller.hoechstfrist_ms`): 30 days.
pub const HOECHSTFRIST_MAX_MS: i64 = 2_592_000_000;

/// The default of the longest deadline: 8 hours.
pub const HOECHSTFRIST_VORGABE_MS: i64 = 28_800_000;

/// Which case of the access holds (`hersteller.fall`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Herstellerfall {
    /// No access (the default and the case of the pilot).
    Kein,
    /// An access with a deadline.
    Befristet,
    /// An access with or without a deadline.
    Dauerhaft,
}

impl Herstellerfall {
    /// The case of its text, `None` for any other text.
    #[must_use]
    pub fn aus_text(text: &str) -> Option<Self> {
        match text {
            "kein" => Some(Self::Kein),
            "befristet" => Some(Self::Befristet),
            "dauerhaft" => Some(Self::Dauerhaft),
            _ => None,
        }
    }
}

/// The rules of the company for the access of the maker (block `stelle.hersteller`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HerstellerRegeln {
    /// `hersteller.fall`.
    pub fall: Herstellerfall,
    /// `hersteller.hoechstfrist_ms`: the longest deadline of one access.
    pub hoechstfrist_ms: i64,
    /// `hersteller.rollen`: who may grant and end an access.
    pub rollen: Vec<Rolle>,
}

impl Default for HerstellerRegeln {
    /// The defaults of the contract: `kein`, 8 hours, `admin`.
    fn default() -> Self {
        Self {
            fall: Herstellerfall::Kein,
            hoechstfrist_ms: HOECHSTFRIST_VORGABE_MS,
            rollen: vec![Rolle::Admin],
        }
    }
}

/// The state of an access (version 2, section 4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zugangszustand {
    /// The maker may ask until the end.
    Aktiv,
    /// The deadline came (end).
    Abgelaufen,
    /// A person with a role ended it (end).
    Beendet,
}

impl Zugangszustand {
    /// The fixed text of the state.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Aktiv => "aktiv",
            Self::Abgelaufen => "abgelaufen",
            Self::Beendet => "beendet",
        }
    }
}

/// One access: its end (none for a lasting one) and its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Zugang {
    /// The end of the deadline; `None` for an access without one (case `dauerhaft`).
    pub(crate) bis: Option<i64>,
    pub(crate) zustand: Zugangszustand,
}

impl Zugang {
    /// `befristet` with an end, `dauerhaft` without one: the field `fall` of the line.
    pub(crate) fn fall(&self) -> &'static str {
        if self.bis.is_some() {
            "befristet"
        } else {
            "dauerhaft"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_those_of_the_contract() {
        let r = HerstellerRegeln::default();
        assert_eq!(r.fall, Herstellerfall::Kein);
        assert_eq!(r.hoechstfrist_ms, 28_800_000);
        assert_eq!(r.rollen, [Rolle::Admin]);
        for (text, fall) in [
            ("kein", Herstellerfall::Kein),
            ("befristet", Herstellerfall::Befristet),
            ("dauerhaft", Herstellerfall::Dauerhaft),
        ] {
            assert_eq!(Herstellerfall::aus_text(text), Some(fall));
        }
        assert_eq!(Herstellerfall::aus_text("Kein"), None);
        assert_eq!(Herstellerfall::aus_text(""), None);
    }

    #[test]
    fn the_case_of_a_line_follows_the_end() {
        let mit = Zugang {
            bis: Some(1),
            zustand: Zugangszustand::Aktiv,
        };
        let ohne = Zugang {
            bis: None,
            zustand: Zugangszustand::Aktiv,
        };
        assert_eq!(mit.fall(), "befristet");
        assert_eq!(ohne.fall(), "dauerhaft");
        assert_eq!(Zugangszustand::Aktiv.text(), "aktiv");
        assert_eq!(Zugangszustand::Abgelaufen.text(), "abgelaufen");
        assert_eq!(Zugangszustand::Beendet.text(), "beendet");
    }
}

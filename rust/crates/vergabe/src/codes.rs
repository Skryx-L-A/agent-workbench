//! The codes of the assignment point (contract vergabe, sections 8 and 13) with their fixed ASCII reasons.

/// A refusal of the assignment point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// `vg.form`: too large, not strictly readable, unknown kind or open form.
    Form,
    /// `vg.fassung_unbekannt`: `fassung` is not 1.
    FassungUnbekannt,
    /// `vg.code_ungueltig`: coupling code unknown, used or expired.
    CodeUngueltig,
    /// `vg.kopplung_abgelehnt`: the human refused the coupling.
    KopplungAbgelehnt,
    /// `vg.kopplung_abgelaufen`: no confirmation within 600 s.
    KopplungAbgelaufen,
    /// `vg.nicht_gekoppelt`: the device is not coupled.
    NichtGekoppelt,
    /// `vg.widerrufen`: the coupling is revoked.
    Widerrufen,
    /// `vg.signatur`: the signature is not valid.
    Signatur,
    /// `vg.zeit`: `zeit_ms` more than 60 000 ms off the clock.
    Zeit,
    /// `vg.folge`: `folge` not greater than the highest accepted one.
    Folge,
    /// `vg.vergabe_unbekannt`: outcome or abort for an unknown assignment.
    VergabeUnbekannt,
    /// `vg.geraet_fremd`: outcome for an assignment of another device.
    GeraetFremd,
    /// `vg.ausgang_reihenfolge`: `beendet` before the start outcome.
    AusgangReihenfolge,
    /// `vg.ausgang_widerspruch`: a second, different outcome of the same stage.
    AusgangWiderspruch,
    /// `vg.geraet_bekannt`: coupling with a key that is coupled already (section 13).
    GeraetBekannt,
    /// `vg.person_fremd`: a human acts on a device or coupling of another person (section 13).
    PersonFremd,
    /// `vg.anmeldung_alt`: confirmation without a fresh sign-in (section 13).
    AnmeldungAlt,
    /// `vg.frist`: validity of an assignment not 1 to 600 000 ms (section 13).
    Frist,
    /// `vg.kennungen_erschoepft`: the counter is at the end of its form (section 13).
    KennungenErschoepft,
    /// `vg.bereits_beendet`: abort of an assignment with an end outcome (section 13).
    BereitsBeendet,
    /// A code of contract 1 for the start structure (`start.<code>`), unchanged.
    Start(&'static str),
}

impl Code {
    /// The code of the contract, such as `vg.form`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Form => "vg.form",
            Self::FassungUnbekannt => "vg.fassung_unbekannt",
            Self::CodeUngueltig => "vg.code_ungueltig",
            Self::KopplungAbgelehnt => "vg.kopplung_abgelehnt",
            Self::KopplungAbgelaufen => "vg.kopplung_abgelaufen",
            Self::NichtGekoppelt => "vg.nicht_gekoppelt",
            Self::Widerrufen => "vg.widerrufen",
            Self::Signatur => "vg.signatur",
            Self::Zeit => "vg.zeit",
            Self::Folge => "vg.folge",
            Self::VergabeUnbekannt => "vg.vergabe_unbekannt",
            Self::GeraetFremd => "vg.geraet_fremd",
            Self::AusgangReihenfolge => "vg.ausgang_reihenfolge",
            Self::AusgangWiderspruch => "vg.ausgang_widerspruch",
            Self::GeraetBekannt => "vg.geraet_bekannt",
            Self::PersonFremd => "vg.person_fremd",
            Self::AnmeldungAlt => "vg.anmeldung_alt",
            Self::Frist => "vg.frist",
            Self::KennungenErschoepft => "vg.kennungen_erschoepft",
            Self::BereitsBeendet => "vg.bereits_beendet",
            Self::Start(code) => code,
        }
    }

    /// The fixed reason: ASCII, never a path, a person or a content.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Self::Form => "Nachricht hat falsche Form",
            Self::FassungUnbekannt => "Fassung unbekannt",
            Self::CodeUngueltig => "Kopplungscode ungueltig",
            Self::KopplungAbgelehnt => "Kopplung abgelehnt",
            Self::KopplungAbgelaufen => "Kopplung abgelaufen",
            Self::NichtGekoppelt => "Geraet nicht gekoppelt",
            Self::Widerrufen => "Kopplung widerrufen",
            Self::Signatur => "Signatur ungueltig",
            Self::Zeit => "Zeit weicht ab",
            Self::Folge => "Folge nicht steigend",
            Self::VergabeUnbekannt => "Vergabe unbekannt",
            Self::GeraetFremd => "Vergabe eines anderen Geraets",
            Self::AusgangReihenfolge => "Ausgang in falscher Reihenfolge",
            Self::AusgangWiderspruch => "Ausgang widerspricht",
            Self::GeraetBekannt => "Geraet schon gekoppelt",
            Self::PersonFremd => "Geraet einer anderen Person",
            Self::AnmeldungAlt => "Frische Anmeldung noetig",
            Self::Frist => "Gueltigkeit ausserhalb des Bereichs",
            Self::KennungenErschoepft => "Kennungen erschoepft, Neustart noetig",
            Self::BereitsBeendet => "Vergabe schon beendet",
            Self::Start(_) => "Start-Struktur ungueltig",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Code;

    #[test]
    fn every_code_has_the_prefix_and_an_ascii_reason() {
        let alle = [
            Code::Form,
            Code::FassungUnbekannt,
            Code::CodeUngueltig,
            Code::KopplungAbgelehnt,
            Code::KopplungAbgelaufen,
            Code::NichtGekoppelt,
            Code::Widerrufen,
            Code::Signatur,
            Code::Zeit,
            Code::Folge,
            Code::VergabeUnbekannt,
            Code::GeraetFremd,
            Code::AusgangReihenfolge,
            Code::AusgangWiderspruch,
            Code::GeraetBekannt,
            Code::PersonFremd,
            Code::AnmeldungAlt,
            Code::Frist,
            Code::KennungenErschoepft,
            Code::BereitsBeendet,
        ];
        for c in alle {
            assert!(c.code().starts_with("vg."), "{}", c.code());
            assert!(c.grund().is_ascii() && !c.grund().is_empty());
        }
        assert_eq!(Code::Start("start.zu_gross").code(), "start.zu_gross");
    }
}

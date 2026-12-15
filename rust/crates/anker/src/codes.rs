//! The codes of section 10: name, exit of the programs that end with it, fixed ASCII reason.

/// One code of section 10. `Intern` is the code without a case (exit 70).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(
    missing_docs,
    reason = "each variant is named like its code; section 10 describes it"
)]
pub enum Code {
    ZuGross,
    NichtKanonisch,
    OpUnbekannt,
    Peer,
    EingabeUngueltig,
    Begruendung,
    PaketUnlesbar,
    NachweisFehlt,
    NachweisKlasse,
    NachweisUngueltig,
    NachweisVerbraucht,
    NachweisZuSchnell,
    NachweisAbgelaufen,
    ZuViele,
    MenschNoetig,
    TeileAusstehend,
    BauscheinForm,
    Signatur,
    PaketAbweichend,
    Zweig,
    Plattform,
    Gesperrt,
    Rueckschritt,
    Rueckweg,
    ScheinUnbekannt,
    Abgebrochen,
    ArtUnbekannt,
    KeineFreigabe,
    FreigabeVerbraucht,
    FreigabeAbgelaufen,
    Kernabbild,
    Aufruf,
    StammRechte,
    StammUngueltig,
    Konto,
    SchluesselRechte,
    AblageRechte,
    EndpunktBelegt,
    ScheinForm,
    Besitzer,
    ScheinVerbraucht,
    Wartet,
    ScheinAbgelaufen,
    Installation,
    Nachpruefung,
    NichtErreichbar,
    DienstUnecht,
    HookUngebunden,
    HarnessUngebunden,
    KontoAdmin,
    KontoLesbar,
    KontoSchreibbar,
    KontoNichtGebaut,
    Intern,
}

/// Every code, in the order of the table of section 10, `Intern` last.
pub const ALLE: [Code; 54] = [
    Code::ZuGross,
    Code::NichtKanonisch,
    Code::OpUnbekannt,
    Code::Peer,
    Code::EingabeUngueltig,
    Code::Begruendung,
    Code::PaketUnlesbar,
    Code::NachweisFehlt,
    Code::NachweisKlasse,
    Code::NachweisUngueltig,
    Code::NachweisVerbraucht,
    Code::NachweisZuSchnell,
    Code::NachweisAbgelaufen,
    Code::ZuViele,
    Code::MenschNoetig,
    Code::TeileAusstehend,
    Code::BauscheinForm,
    Code::Signatur,
    Code::PaketAbweichend,
    Code::Zweig,
    Code::Plattform,
    Code::Gesperrt,
    Code::Rueckschritt,
    Code::Rueckweg,
    Code::ScheinUnbekannt,
    Code::Abgebrochen,
    Code::ArtUnbekannt,
    Code::KeineFreigabe,
    Code::FreigabeVerbraucht,
    Code::FreigabeAbgelaufen,
    Code::Kernabbild,
    Code::Aufruf,
    Code::StammRechte,
    Code::StammUngueltig,
    Code::Konto,
    Code::SchluesselRechte,
    Code::AblageRechte,
    Code::EndpunktBelegt,
    Code::ScheinForm,
    Code::Besitzer,
    Code::ScheinVerbraucht,
    Code::Wartet,
    Code::ScheinAbgelaufen,
    Code::Installation,
    Code::Nachpruefung,
    Code::NichtErreichbar,
    Code::DienstUnecht,
    Code::HookUngebunden,
    Code::HarnessUngebunden,
    Code::KontoAdmin,
    Code::KontoLesbar,
    Code::KontoSchreibbar,
    Code::KontoNichtGebaut,
    Code::Intern,
];

impl Code {
    /// The name of the code, as in answers, lines and on stderr.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Code::ZuGross => "anker.zu_gross",
            Code::NichtKanonisch => "anker.nicht_kanonisch",
            Code::OpUnbekannt => "anker.op_unbekannt",
            Code::Peer => "anker.peer",
            Code::EingabeUngueltig => "anker.eingabe_ungueltig",
            Code::Begruendung => "anker.begruendung",
            Code::PaketUnlesbar => "anker.paket_unlesbar",
            Code::NachweisFehlt => "anker.nachweis_fehlt",
            Code::NachweisKlasse => "anker.nachweis_klasse",
            Code::NachweisUngueltig => "anker.nachweis_ungueltig",
            Code::NachweisVerbraucht => "anker.nachweis_verbraucht",
            Code::NachweisZuSchnell => "anker.nachweis_zu_schnell",
            Code::NachweisAbgelaufen => "anker.nachweis_abgelaufen",
            Code::ZuViele => "anker.zu_viele",
            Code::MenschNoetig => "anker.mensch_noetig",
            Code::TeileAusstehend => "anker.teile_ausstehend",
            Code::BauscheinForm => "anker.bauschein_form",
            Code::Signatur => "anker.signatur",
            Code::PaketAbweichend => "anker.paket_abweichend",
            Code::Zweig => "anker.zweig",
            Code::Plattform => "anker.plattform",
            Code::Gesperrt => "anker.gesperrt",
            Code::Rueckschritt => "anker.rueckschritt",
            Code::Rueckweg => "anker.rueckweg",
            Code::ScheinUnbekannt => "anker.schein_unbekannt",
            Code::Abgebrochen => "anker.abgebrochen",
            Code::ArtUnbekannt => "anker.art_unbekannt",
            Code::KeineFreigabe => "anker.keine_freigabe",
            Code::FreigabeVerbraucht => "anker.freigabe_verbraucht",
            Code::FreigabeAbgelaufen => "anker.freigabe_abgelaufen",
            Code::Kernabbild => "anker.kernabbild",
            Code::Aufruf => "anker.aufruf",
            Code::StammRechte => "anker.stamm_rechte",
            Code::StammUngueltig => "anker.stamm_ungueltig",
            Code::Konto => "anker.konto",
            Code::SchluesselRechte => "anker.schluessel_rechte",
            Code::AblageRechte => "anker.ablage_rechte",
            Code::EndpunktBelegt => "anker.endpunkt_belegt",
            Code::ScheinForm => "anker.schein_form",
            Code::Besitzer => "anker.besitzer",
            Code::ScheinVerbraucht => "anker.schein_verbraucht",
            Code::Wartet => "anker.wartet",
            Code::ScheinAbgelaufen => "anker.schein_abgelaufen",
            Code::Installation => "anker.installation",
            Code::Nachpruefung => "anker.nachpruefung",
            Code::NichtErreichbar => "anker.nicht_erreichbar",
            Code::DienstUnecht => "anker.dienst_unecht",
            Code::HookUngebunden => "anker.hook_ungebunden",
            Code::HarnessUngebunden => "anker.harness_ungebunden",
            Code::KontoAdmin => "anker.konto_admin",
            Code::KontoLesbar => "anker.konto_lesbar",
            Code::KontoSchreibbar => "anker.konto_schreibbar",
            Code::KontoNichtGebaut => "anker.konto_nicht_gebaut",
            Code::Intern => "anker.intern",
        }
    }

    /// The code with the name `text`, if there is one.
    #[must_use]
    pub fn aus_text(text: &str) -> Option<Code> {
        ALLE.into_iter().find(|c| c.text() == text)
    }

    /// The fixed ASCII reason of section 10.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Code::ZuGross => "Zeile zu gross",
            Code::NichtKanonisch => "Zeile nicht kanonisch",
            Code::OpUnbekannt => "Vorgang unbekannt",
            Code::Peer => "Aufrufer nicht zugelassen",
            Code::EingabeUngueltig => "Eingabe ungueltig",
            Code::Begruendung => "Begruendung fehlt oder ungueltig",
            Code::PaketUnlesbar => "Paket nicht lesbar",
            Code::NachweisFehlt => "Nachweis fehlt",
            Code::NachweisKlasse => "Nachweis dieser Klasse gilt nicht",
            Code::NachweisUngueltig => "Nachweis ungueltig",
            Code::NachweisVerbraucht => "Nachweis schon verbraucht",
            Code::NachweisZuSchnell => "Nachweis vor der Mindestzeit",
            Code::NachweisAbgelaufen => "Herausforderung abgelaufen",
            Code::ZuViele => "zu viele offene Herausforderungen",
            Code::MenschNoetig => "Mensch noetig",
            Code::TeileAusstehend => {
                "bestaetigte Ankerteile nicht ausgerollt; Mensch bestaetigt mit Nachweis"
            }
            Code::BauscheinForm => "Bauschein ungueltig",
            Code::Signatur => "Signatur ungueltig",
            Code::PaketAbweichend => "Paket weicht ab",
            Code::Zweig => "nicht vom Hauptzweig",
            Code::Plattform => "andere Plattform",
            Code::Gesperrt => "Paket gesperrt",
            Code::Rueckschritt => "Fassung nicht neuer",
            Code::Rueckweg => "Rueckweg nur auf den Vorgaenger",
            Code::ScheinUnbekannt => "Schein unbekannt",
            Code::Abgebrochen => "Schein abgebrochen",
            Code::ArtUnbekannt => "Art unbekannt",
            Code::KeineFreigabe => "keine Freigabe",
            Code::FreigabeVerbraucht => "Freigabe verbraucht",
            Code::FreigabeAbgelaufen => "Freigabe abgelaufen",
            Code::Kernabbild => "Kernabbild nicht abschirmbar",
            Code::Aufruf => "falscher Aufruf",
            Code::StammRechte => "Ankerstamm hat falsche Rechte",
            Code::StammUngueltig => "Ankerstamm ungueltig",
            Code::Konto => "falsches Konto",
            Code::SchluesselRechte => "Schluesselablage hat falsche Rechte",
            Code::AblageRechte => "Zustand oder Kette hat falsche Rechte",
            Code::EndpunktBelegt => "Endpunkt schon belegt",
            Code::ScheinForm => "Schein ungueltig",
            Code::Besitzer => "Schein hat fremden Besitzer",
            Code::ScheinVerbraucht => "Schein schon eingeloest",
            Code::Wartet => "Wartefrist laeuft",
            Code::ScheinAbgelaufen => "Schein abgelaufen",
            Code::Installation => "Installation gescheitert",
            Code::Nachpruefung => "Nachpruefung rot, Rueckweg ausgefuehrt",
            Code::NichtErreichbar => "Anker nicht erreichbar",
            Code::DienstUnecht => "Anker nicht echt",
            Code::HookUngebunden => "Hook nicht gebunden",
            Code::HarnessUngebunden => "Harness nicht gebunden",
            Code::KontoAdmin => "Orchestrator-Konto in einer Admin-Gruppe",
            Code::KontoLesbar => "Heim des Orchestrator-Kontos fuer andere offen",
            Code::KontoSchreibbar => "Eingabe des Orchestrator-Kontos fuer andere schreibbar",
            Code::KontoNichtGebaut => "Pruefung des Orchestrator-Kontos nicht gebaut",
            Code::Intern => "interner Fehler",
        }
    }

    /// The exit of a program that ends with this code; `None` for a code that only the service answers (no exit).
    #[must_use]
    pub fn exit(self) -> Option<u8> {
        match self {
            Code::Signatur
            | Code::PaketAbweichend
            | Code::Zweig
            | Code::Plattform
            | Code::Gesperrt
            | Code::Rueckschritt
            | Code::Rueckweg
            | Code::Abgebrochen
            | Code::ScheinForm
            | Code::Besitzer
            | Code::ScheinVerbraucht
            | Code::ScheinAbgelaufen
            | Code::Nachpruefung
            | Code::HookUngebunden
            | Code::HarnessUngebunden
            | Code::KontoAdmin
            | Code::KontoLesbar
            | Code::KontoSchreibbar
            | Code::KontoNichtGebaut => Some(1),
            Code::Kernabbild => Some(5),
            Code::Aufruf => Some(64),
            Code::NichtErreichbar | Code::DienstUnecht => Some(69),
            Code::Installation | Code::Intern => Some(70),
            Code::EndpunktBelegt => Some(74),
            Code::Wartet => Some(75),
            Code::StammRechte
            | Code::StammUngueltig
            | Code::Konto
            | Code::SchluesselRechte
            | Code::AblageRechte => Some(78),
            _ => None,
        }
    }

    /// The exit of a program ending with this code: the exit of section 10, or 70 for a code without one.
    #[must_use]
    pub fn programm_exit(self) -> u8 {
        self.exit().unwrap_or(70)
    }

    /// The one line `<code>: <grund>` for stderr and the system log (section 8.2), without a path and without content.
    #[must_use]
    pub fn zeile(self) -> String {
        format!("{}: {}", self.text(), self.grund())
    }
}

#[cfg(test)]
mod tests {
    use super::{ALLE, Code};

    #[test]
    fn names_are_unique_and_found_again() {
        for c in ALLE {
            assert_eq!(Code::aus_text(c.text()), Some(c));
        }
        assert_eq!(Code::aus_text("anker.gibt_es_nicht"), None);
        assert_eq!(
            Code::Rueckweg.zeile(),
            "anker.rueckweg: Rueckweg nur auf den Vorgaenger"
        );
        assert_eq!(Code::Peer.programm_exit(), 70);
        assert_eq!(Code::Wartet.programm_exit(), 75);
    }
}

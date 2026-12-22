//! Every code of the point with its fixed reason (contract 6, section 8; contract 1 and contract 2 for `start.*`
//! and `einst.*`).

/// A fixed code with a fixed ASCII reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    missing_docs,
    reason = "each variant is the code of the same name in the table of `Code::code`"
)]
pub enum Code {
    ZeitUngueltig,
    AufruferNichtErlaubt,
    EingabeUngueltig,
    SitzungVergeben,
    ServerUnbekannt,
    SitzungUnbekannt,
    FristUngueltig,
    AnfragenErschoepft,
    AnfrageUnbekannt,
    AnfrageAbgelaufen,
    BereitsEntschieden,
    NichtFreigegeben,
    AnfrageAbgelehnt,
    BereitsEingeloest,
    DigestAbweichend,
    NachweisUngueltig,
    ProtokollFehler,
    PersonFehler,
    VorgabeFehlt,
    HarnessNichtErlaubt,
    ModellNichtErlaubt,
    EffortNichtErlaubt,
    WorkerHoechstzahl,
    ZusageUngueltig,
    OrchestratorIstWorker,
    RouteUnbekannt,
    WorkerKlasseHoeher,
    WorkerFremderKunde,
    ZusagenErschoepft,
    PseudonymGrenze,
    /// A code and a reason of contract 1 or 2, as the crate `start` or `einstellungen` reports them.
    Vertrag(&'static str, &'static str),
}

impl Code {
    /// `einst.frist_bereich` of contract 2: a deadline of a server outside of its range. The point refuses with
    /// it a deadline of the crate that does not fit in `i64`.
    pub(crate) const FRIST_BEREICH: Self =
        Self::Vertrag("einst.frist_bereich", "Frist ausserhalb des Bereichs");
    /// `brain_mensch` with another server than `brain` (version 2, section 4.4, stage 4.0).
    pub(crate) const SERVER_NICHT_ERLAUBT: Self = Self::Vertrag(
        "stelle.server_nicht_erlaubt",
        "Server fuer diesen Aufrufer nicht erlaubt",
    );
    /// Stage 16b (section 4, "Stufe 16b an der Stelle"): the account may not use the route, or the company default that the
    /// configuration names cannot be read.
    pub(crate) const ROUTE_NICHT_FREIGEGEBEN: Self = Self::Vertrag(
        "stelle.route_nicht_freigegeben",
        "Route fuer dieses Konto nicht freigegeben",
    );
    /// A nonce of a valid proof came a second time (version 2, section 5).
    pub(crate) const NONCE_BENUTZT: Self =
        Self::Vertrag("stelle.nonce_benutzt", "Nachweis schon benutzt");
    /// The person lacks the role the operation needs (version 2, section 4.6).
    pub(crate) const ROLLE_FEHLT: Self = Self::Vertrag("stelle.rolle_fehlt", "Rolle fehlt");
    /// A look without a required purpose or with one outside the list (version 2, section 4.6).
    pub(crate) const ZWECK_UNGUELTIG: Self =
        Self::Vertrag("stelle.zweck_ungueltig", "Zweck fehlt oder unbekannt");
    /// The rule of a look is `niemand` (version 2, section 4.6, B08).
    pub(crate) const EINSICHT_AUS: Self = Self::Vertrag("stelle.einsicht_aus", "Einsicht aus");
    /// No request of a look with this identifier (version 2, section 4.6).
    pub(crate) const ANTRAG_UNBEKANNT: Self =
        Self::Vertrag("stelle.antrag_unbekannt", "Antrag unbekannt");
    /// The deadline of the request or of the pick-up passed (version 2, section 4.6).
    pub(crate) const ANTRAG_ABGELAUFEN: Self =
        Self::Vertrag("stelle.antrag_abgelaufen", "Antrag abgelaufen");
    /// The pick-up of a request that nobody confirmed yet (version 2, section 4.6).
    pub(crate) const ANTRAG_NICHT_BESTAETIGT: Self =
        Self::Vertrag("stelle.antrag_nicht_bestaetigt", "Antrag nicht bestaetigt");
    /// Another person than the requester picks up (version 2, section 4.6).
    pub(crate) const NICHT_ANTRAGSTELLER: Self = Self::Vertrag(
        "stelle.nicht_antragsteller",
        "Nur der Antragsteller holt ab",
    );
    /// The pick-up of a look that was picked up already (version 2, section 4.6).
    pub(crate) const BEREITS_ABGEHOLT: Self =
        Self::Vertrag("stelle.bereits_abgeholt", "Ergebnis schon abgeholt");
    /// More valid `mcp.anfragen` of `brain_mensch` in one window than the limit (addendum 17.12.2026, M3).
    pub(crate) const HANDELN_GRENZE: Self = Self::Vertrag(
        "stelle.handeln_grenze",
        "Zu viele Anfragen von brain_mensch",
    );
    /// The session already has as many running requests as allowed (version 2, section 6.1).
    pub(crate) const ZU_VIELE_OFFEN: Self =
        Self::Vertrag("stelle.zu_viele_offen", "Zu viele offene Anfragen");
    /// The person of the request releases her own request although a second person is required (version 2, section 4.3).
    pub(crate) const SELBE_PERSON: Self = Self::Vertrag(
        "stelle.selbe_person",
        "Dieselbe Person darf hier nicht entscheiden",
    );

    /// The review date of the server has passed (section 19.2, addendum 18.12.2026).
    pub(crate) const PRUEFDATUM_ABGELAUFEN: Self = Self::Vertrag(
        "stelle.pruefdatum_abgelaufen",
        "Pruefdatum des Servers abgelaufen",
    );

    /// The inventory of the server is not released (section 21, addendum 18.12.2026; contract 2, `inventar_freigegeben`).
    pub(crate) const INVENTAR_FEHLT: Self = Self::Vertrag(
        "stelle.inventar_fehlt",
        "Inventar des Servers nicht freigegeben",
    );

    /// The case of the access of the maker is `kein` (version 2, section 4.1).
    pub(crate) const HERSTELLER_AUS: Self =
        Self::Vertrag("stelle.hersteller_aus", "Herstellerzugang aus");
    /// Another access of the maker is active (version 2, section 4.1).
    pub(crate) const ZUGANG_AKTIV: Self =
        Self::Vertrag("stelle.zugang_aktiv", "Zugang schon aktiv");
    /// No access with this identifier (version 2, section 4.1).
    pub(crate) const ZUGANG_UNBEKANNT: Self =
        Self::Vertrag("stelle.zugang_unbekannt", "Zugang unbekannt");
    /// The deadline of the access came (version 2, section 4.1).
    pub(crate) const ZUGANG_ABGELAUFEN: Self =
        Self::Vertrag("stelle.zugang_abgelaufen", "Zugang abgelaufen");
    /// The access was ended (version 2, section 4.1).
    pub(crate) const ZUGANG_BEENDET: Self =
        Self::Vertrag("stelle.zugang_beendet", "Zugang beendet");
    /// No duty of this name (version 2, section 4.5).
    pub(crate) const PFLICHT_UNBEKANNT: Self =
        Self::Vertrag("stelle.pflicht_unbekannt", "Pflicht unbekannt");
    /// The duty has the value already (version 2, section 4.5).
    pub(crate) const PFLICHT_UNVERAENDERT: Self =
        Self::Vertrag("stelle.pflicht_unveraendert", "Wert schon gesetzt");
    /// A request for the same duty is open (version 2, section 4.5).
    pub(crate) const ANTRAG_LAEUFT: Self =
        Self::Vertrag("stelle.antrag_laeuft", "Antrag laeuft schon");
    /// The rule file is not the one of the last line `regel.geaendert` (version 2, section 4.5).
    pub(crate) const REGEL_KETTE_WEICHT_AB: Self = Self::Vertrag(
        "stelle.regel_kette_weicht_ab",
        "Regeldatei weicht von der Kette ab",
    );

    /// The code and its reason, as the tables of the contracts list them.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one arm per code of the tables")]
    pub fn paar(self) -> (&'static str, &'static str) {
        match self {
            Self::ZeitUngueltig => ("stelle.zeit_ungueltig", "Zeit ungueltig"),
            Self::AufruferNichtErlaubt => {
                ("stelle.aufrufer_nicht_erlaubt", "Aufrufer nicht erlaubt")
            }
            Self::EingabeUngueltig => ("stelle.eingabe_ungueltig", "Eingabe ungueltig"),
            Self::SitzungVergeben => ("stelle.sitzung_vergeben", "Sitzung schon vergeben"),
            Self::ServerUnbekannt => ("stelle.server_unbekannt", "Server unbekannt"),
            Self::SitzungUnbekannt => ("stelle.sitzung_unbekannt", "Sitzung unbekannt"),
            Self::FristUngueltig => ("stelle.frist_ungueltig", "Frist ausserhalb der Vorgabe"),
            Self::AnfragenErschoepft => (
                "stelle.anfragen_erschoepft",
                "Kennungen erschoepft, Neustart noetig",
            ),
            Self::AnfrageUnbekannt => ("stelle.anfrage_unbekannt", "Anfrage unbekannt"),
            Self::AnfrageAbgelaufen => ("stelle.anfrage_abgelaufen", "Anfrage abgelaufen"),
            Self::BereitsEntschieden => ("stelle.bereits_entschieden", "Anfrage schon entschieden"),
            Self::NichtFreigegeben => ("stelle.nicht_freigegeben", "Anfrage nicht freigegeben"),
            Self::AnfrageAbgelehnt => ("stelle.anfrage_abgelehnt", "Anfrage abgelehnt"),
            Self::BereitsEingeloest => ("stelle.bereits_eingeloest", "Freigabe schon eingeloest"),
            Self::DigestAbweichend => (
                "stelle.digest_abweichend",
                "Aufruf weicht von der Anfrage ab",
            ),
            Self::NachweisUngueltig => ("stelle.nachweis_ungueltig", "Nachweis ungueltig"),
            Self::ProtokollFehler => ("stelle.protokoll_fehler", "Protokoll nicht schreibbar"),
            Self::PersonFehler => ("stelle.person_fehler", "Pseudonym nicht bildbar"),
            Self::VorgabeFehlt => ("stelle.vorgabe_fehlt", "Vorgabe fehlt oder unsicher"),
            Self::HarnessNichtErlaubt => ("stelle.harness_nicht_erlaubt", "Harness nicht erlaubt"),
            Self::ModellNichtErlaubt => ("stelle.modell_nicht_erlaubt", "Modell nicht erlaubt"),
            Self::EffortNichtErlaubt => ("stelle.effort_nicht_erlaubt", "Effort nicht erlaubt"),
            Self::WorkerHoechstzahl => (
                "stelle.worker_hoechstzahl",
                "Hoechstzahl der Worker erreicht",
            ),
            Self::ZusageUngueltig => ("stelle.zusage_ungueltig", "Zusage fehlt oder passt nicht"),
            Self::OrchestratorIstWorker => (
                "stelle.orchestrator_ist_worker",
                "Orchestrator ist selbst ein Worker",
            ),
            Self::RouteUnbekannt => ("stelle.route_unbekannt", "Route unbekannt"),
            Self::WorkerKlasseHoeher => (
                "stelle.worker_klasse_hoeher",
                "Klasse hoeher als beim Orchestrator",
            ),
            Self::WorkerFremderKunde => (
                "stelle.worker_fremder_kunde",
                "Kunde weicht vom Orchestrator ab",
            ),
            Self::ZusagenErschoepft => (
                "stelle.zusagen_erschoepft",
                "Zusagen erschoepft, Neustart noetig",
            ),
            Self::PseudonymGrenze => ("stelle.pseudonym_grenze", "Zu viele Pseudonymanfragen"),
            Self::Vertrag(code, grund) => (code, grund),
        }
    }

    /// The fixed code, such as `stelle.anfrage_unbekannt`.
    #[must_use]
    pub fn code(self) -> &'static str {
        self.paar().0
    }

    /// The fixed ASCII reason, such as `Anfrage unbekannt`.
    #[must_use]
    pub fn grund(self) -> &'static str {
        self.paar().1
    }
}

/// The code and the reason of a violated stage of contract 2, as the crate reports them. Nothing maps the
/// violation to another code or to success: a violation that this version does not know is refused as well.
impl From<einstellungen::Fehler> for Code {
    fn from(fehler: einstellungen::Fehler) -> Self {
        Self::Vertrag(fehler.code(), fehler.grund())
    }
}

/// The code and the reason of a violated stage of contract 1, as the crate reports them.
impl From<start::Fehler> for Code {
    fn from(fehler: start::Fehler) -> Self {
        Self::Vertrag(fehler.code(), fehler.grund())
    }
}

#[cfg(test)]
mod tests {
    use super::Code;

    #[test]
    fn a_violation_of_the_crates_keeps_its_code_and_reason() {
        let c = Code::from(einstellungen::Fehler::ZuGross);
        assert_eq!(
            (c.code(), c.grund()),
            ("einst.zu_gross", "Einstellungsdatei zu gross")
        );
        let c = Code::from(einstellungen::Fehler::WerkzeugWert);
        assert_eq!(
            (c.code(), c.grund()),
            ("einst.werkzeug_wert", "Werkzeugwert nicht erlaubt")
        );
        let c = Code::from(start::Fehler::ZuGross);
        assert_eq!((c.code(), c.grund()), ("start.zu_gross", "Start zu gross"));
        let c = Code::from(start::Fehler::HarnessRouteUnvertraeglich);
        assert_eq!(
            (c.code(), c.grund()),
            (
                "start.harness_route_unvertraeglich",
                "Harness passt nicht zur Route"
            )
        );
    }

    /// The tables of contracts 1, 2 and 6, copied by hand: every code with its reason.
    #[test]
    #[allow(clippy::too_many_lines, reason = "one row per code of the tables")]
    fn jeder_code_mit_seinem_grund() {
        let tabelle = [
            (
                Code::ZeitUngueltig,
                "stelle.zeit_ungueltig",
                "Zeit ungueltig",
            ),
            (
                Code::AufruferNichtErlaubt,
                "stelle.aufrufer_nicht_erlaubt",
                "Aufrufer nicht erlaubt",
            ),
            (
                Code::EingabeUngueltig,
                "stelle.eingabe_ungueltig",
                "Eingabe ungueltig",
            ),
            (
                Code::SitzungVergeben,
                "stelle.sitzung_vergeben",
                "Sitzung schon vergeben",
            ),
            (
                Code::ServerUnbekannt,
                "stelle.server_unbekannt",
                "Server unbekannt",
            ),
            (
                Code::SitzungUnbekannt,
                "stelle.sitzung_unbekannt",
                "Sitzung unbekannt",
            ),
            (
                Code::FristUngueltig,
                "stelle.frist_ungueltig",
                "Frist ausserhalb der Vorgabe",
            ),
            (
                Code::AnfragenErschoepft,
                "stelle.anfragen_erschoepft",
                "Kennungen erschoepft, Neustart noetig",
            ),
            (
                Code::AnfrageUnbekannt,
                "stelle.anfrage_unbekannt",
                "Anfrage unbekannt",
            ),
            (
                Code::AnfrageAbgelaufen,
                "stelle.anfrage_abgelaufen",
                "Anfrage abgelaufen",
            ),
            (
                Code::BereitsEntschieden,
                "stelle.bereits_entschieden",
                "Anfrage schon entschieden",
            ),
            (
                Code::NichtFreigegeben,
                "stelle.nicht_freigegeben",
                "Anfrage nicht freigegeben",
            ),
            (
                Code::AnfrageAbgelehnt,
                "stelle.anfrage_abgelehnt",
                "Anfrage abgelehnt",
            ),
            (
                Code::BereitsEingeloest,
                "stelle.bereits_eingeloest",
                "Freigabe schon eingeloest",
            ),
            (
                Code::NachweisUngueltig,
                "stelle.nachweis_ungueltig",
                "Nachweis ungueltig",
            ),
            (
                Code::ProtokollFehler,
                "stelle.protokoll_fehler",
                "Protokoll nicht schreibbar",
            ),
            (
                Code::DigestAbweichend,
                "stelle.digest_abweichend",
                "Aufruf weicht von der Anfrage ab",
            ),
            (
                Code::PersonFehler,
                "stelle.person_fehler",
                "Pseudonym nicht bildbar",
            ),
            (
                Code::VorgabeFehlt,
                "stelle.vorgabe_fehlt",
                "Vorgabe fehlt oder unsicher",
            ),
            (
                Code::HarnessNichtErlaubt,
                "stelle.harness_nicht_erlaubt",
                "Harness nicht erlaubt",
            ),
            (
                Code::ModellNichtErlaubt,
                "stelle.modell_nicht_erlaubt",
                "Modell nicht erlaubt",
            ),
            (
                Code::EffortNichtErlaubt,
                "stelle.effort_nicht_erlaubt",
                "Effort nicht erlaubt",
            ),
            (
                Code::WorkerHoechstzahl,
                "stelle.worker_hoechstzahl",
                "Hoechstzahl der Worker erreicht",
            ),
            (
                Code::ZusageUngueltig,
                "stelle.zusage_ungueltig",
                "Zusage fehlt oder passt nicht",
            ),
            (
                Code::OrchestratorIstWorker,
                "stelle.orchestrator_ist_worker",
                "Orchestrator ist selbst ein Worker",
            ),
            (
                Code::RouteUnbekannt,
                "stelle.route_unbekannt",
                "Route unbekannt",
            ),
            (
                Code::WorkerKlasseHoeher,
                "stelle.worker_klasse_hoeher",
                "Klasse hoeher als beim Orchestrator",
            ),
            (
                Code::WorkerFremderKunde,
                "stelle.worker_fremder_kunde",
                "Kunde weicht vom Orchestrator ab",
            ),
            (
                Code::ZusagenErschoepft,
                "stelle.zusagen_erschoepft",
                "Zusagen erschoepft, Neustart noetig",
            ),
            (
                Code::PseudonymGrenze,
                "stelle.pseudonym_grenze",
                "Zu viele Pseudonymanfragen",
            ),
        ];
        for (code, text, grund) in tabelle {
            assert_eq!((code.code(), code.grund()), (text, grund));
            assert!(grund.is_ascii());
        }
    }
}

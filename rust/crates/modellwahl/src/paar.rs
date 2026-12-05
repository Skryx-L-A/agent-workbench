//! The capabilities per harness and the rule for a pair of a working and an advising model (contract `modellwahl`,
//! section 10, addendum A199; decision of the orchestrator, 04.12.2026).
//!
//! - [`TABELLE`] is the fixed table of `faehigkeiten.json`, version [`FASSUNG_FAEHIGKEITEN`]. It never comes from the network and
//!   is never measured at a start; the test `the_table_equals_the_file_of_the_contract` holds it equal to the file.
//! - [`pruefen`] is rule 10.3: `auto`, the advisor of the harness, the provider of the route, the rank and the pairs of the
//!   admin, in this order. The first breach decides; a pair is never dropped silently.
//!
//! The question to the data gate with two recipients (section 10.5) is not here; it belongs to stage 16a of contract 1.

/// The version of the table of capabilities (`faehigkeiten.json`, key `fassung`).
pub const FASSUNG_FAEHIGKEITEN: i64 = 1;
/// Code of a pair that the harness or the route does not carry.
pub const CODE_PAAR_UNGUELTIG: &str = "modellwahl.paar_ungueltig";
/// Code of a pair that the admin has not allowed.
pub const CODE_PAAR_NICHT_ERLAUBT: &str = "modellwahl.paar_nicht_erlaubt";

/// The value of one capability: only [`Belegt::Ja`] is selectable; `nein` and `nicht_belegt` count alike (fail closed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Belegt {
    /// The source names the capability.
    Ja,
    /// The source says that it is missing.
    Nein,
    /// The source does not name it; not disproved.
    NichtBelegt,
}

impl Belegt {
    /// The word of the contract.
    #[must_use]
    pub fn wort(self) -> &'static str {
        match self {
            Belegt::Ja => "ja",
            Belegt::Nein => "nein",
            Belegt::NichtBelegt => "nicht_belegt",
        }
    }
}

/// One column of a row: availability, way and condition (section 10.1). An empty `anbieter` or `modelle` sets no limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Faehigkeit {
    /// `ja`, `nein` or `nicht_belegt`.
    pub verfuegbar: Belegt,
    /// Option, setting or field of the harness; text exactly with `ja`.
    pub weg: Option<&'static str>,
    /// Only these providers of the route; empty: no limit.
    pub anbieter: &'static [&'static str],
    /// Only these models; empty: no limit.
    pub modelle: &'static [&'static str],
    /// The harness calls it experimental.
    pub experimentell: bool,
}

const NB: Faehigkeit = Faehigkeit {
    verfuegbar: Belegt::NichtBelegt,
    weg: None,
    anbieter: &[],
    modelle: &[],
    experimentell: false,
};

const fn ja(weg: &'static str) -> Faehigkeit {
    Faehigkeit {
        verfuegbar: Belegt::Ja,
        weg: Some(weg),
        anbieter: &[],
        modelle: &[],
        experimentell: false,
    }
}

/// The row of one harness with the measured version and the five columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zeile {
    /// The harness.
    pub harness: &'static str,
    /// The measured version of the harness.
    pub version: &'static str,
    /// An advising model.
    pub advisor: Faehigkeit,
    /// An own model per subagent.
    pub subagent_modell: Faehigkeit,
    /// An effort.
    pub effort: Faehigkeit,
    /// A fast mode.
    pub schnell: Faehigkeit,
    /// Output as JSON with token counts.
    pub json_tokens: Faehigkeit,
}

/// The fixed table, stand 04.12.2026 (the documentation of the harnesses, read on that day).
pub const TABELLE: [Zeile; 5] = [
    Zeile {
        harness: "claude",
        version: "2.1.337",
        advisor: Faehigkeit {
            verfuegbar: Belegt::Ja,
            weg: Some("--advisor <modell>; Einstellung advisorModel"),
            anbieter: &["anthropic", "anthropic-aws", "anthropic-google"],
            modelle: &[],
            experimentell: true,
        },
        subagent_modell: ja("Feld model der Subagent-Definition; CLAUDE_CODE_SUBAGENT_MODEL"),
        effort: ja("--effort low|medium|high|xhigh|max|ultracode"),
        schnell: Faehigkeit {
            verfuegbar: Belegt::Ja,
            weg: Some("--settings mit fastMode true"),
            anbieter: &[],
            modelle: &["claude-fable-5-2", "claude-opus-5-5", "claude-opus-5"],
            experimentell: false,
        },
        json_tokens: ja("-p --output-format json"),
    },
    Zeile {
        harness: "codex",
        version: "0.174.0",
        advisor: NB,
        subagent_modell: ja("agents.default_subagent_model"),
        effort: ja("model_reasoning_effort"),
        schnell: ja("features.fast_mode; service_tier fast"),
        json_tokens: ja("exec --json"),
    },
    Zeile {
        harness: "copilot",
        version: "1.0.120",
        advisor: NB,
        subagent_modell: ja("Feld model eines eigenen Agenten"),
        effort: ja("--reasoning-effort none|minimal|low|medium|high|xhigh|max"),
        schnell: NB,
        json_tokens: ja("--usage-output-file"),
    },
    Zeile {
        harness: "opencode",
        version: "2.3.2",
        advisor: NB,
        subagent_modell: ja("Feld model eines Agenten"),
        effort: ja("Variante des Modells"),
        schnell: NB,
        json_tokens: NB,
    },
    Zeile {
        harness: "pi",
        version: "1.8.0",
        advisor: NB,
        subagent_modell: Faehigkeit {
            verfuegbar: Belegt::Nein,
            weg: None,
            anbieter: &[],
            modelle: &[],
            experimentell: false,
        },
        effort: ja("--thinking off|minimal|low|medium|high|xhigh|max"),
        schnell: NB,
        json_tokens: ja("--mode json"),
    },
];

/// The rank per model, higher is stronger (section 10.3; only the row with `claude-haiku-5-5` as the working model is
/// documented, the rest follows the family, OPEN M19).
pub const RAENGE: [(&str, u8); 7] = [
    ("claude-haiku-5-5", 1),
    ("claude-sonnet-5", 2),
    ("claude-sonnet-5-5", 2),
    ("claude-opus-4-7", 3),
    ("claude-opus-5", 3),
    ("claude-opus-5-5", 3),
    ("claude-fable-5-2", 4),
];

/// The row of `harness`, or `None` for a harness without a row.
#[must_use]
pub fn zeile(harness: &str) -> Option<&'static Zeile> {
    TABELLE.iter().find(|z| z.harness == harness)
}

/// The rank of `modell`, compared byte for byte; `None` for a model without a rank (a short name such as `opus` too).
#[must_use]
pub fn rang(modell: &str) -> Option<u8> {
    RAENGE.iter().find(|(m, _)| *m == modell).map(|(_, r)| *r)
}

/// One pair of the admin (catalogue key `modellpaare` of contract `regelebenen`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paar {
    /// The provider of the route.
    pub anbieter: String,
    /// The working model.
    pub arbeitet: String,
    /// The advising model.
    pub beraet: String,
}

/// Why a pair blocks the start: the code tells who has to act, the reason which rule broke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sperre {
    /// The adviser carries `auto` as a part of its own.
    Auto,
    /// The harness has no row, or its advisor is not `ja`.
    AdvisorNichtJa,
    /// The provider of the route is not one of the advisor's providers.
    AnbieterOhneAdvisor,
    /// The working model or the adviser has no rank.
    RangUnbekannt,
    /// The adviser ranks lower than the working model.
    BeraterNiedriger,
    /// The pairs of the admin cannot be read.
    PaareNichtLesbar,
    /// The pair is not among the effective pairs.
    PaarFehlt,
}

impl Sperre {
    /// [`CODE_PAAR_UNGUELTIG`] or [`CODE_PAAR_NICHT_ERLAUBT`].
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Sperre::PaareNichtLesbar | Sperre::PaarFehlt => CODE_PAAR_NICHT_ERLAUBT,
            _ => CODE_PAAR_UNGUELTIG,
        }
    }

    /// The reason of the contract.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Sperre::Auto => "auto",
            Sperre::AdvisorNichtJa => "advisor_nicht_ja",
            Sperre::AnbieterOhneAdvisor => "anbieter_ohne_advisor",
            Sperre::RangUnbekannt => "rang_unbekannt",
            Sperre::BeraterNiedriger => "berater_niedriger",
            Sperre::PaareNichtLesbar => "paare_nicht_lesbar",
            Sperre::PaarFehlt => "paar_fehlt",
        }
    }
}

/// Rule 10.3 for a start with `harness`, the provider `anbieter` of the route, the working `modell` and the adviser
/// `berater`. `paare` is the effective list of the admin, `Err(())` if it cannot be read. `Ok(())` means the pair holds and
/// the question to the gate carries both recipients. A start without an adviser does not call this.
///
/// # Errors
///
/// The first broken rule as [`Sperre`].
pub fn pruefen(
    harness: &str,
    anbieter: &str,
    modell: &str,
    berater: &str,
    paare: Result<&[Paar], ()>,
) -> Result<(), Sperre> {
    if crate::fuehrt_auto(berater) {
        return Err(Sperre::Auto);
    }
    let advisor = match zeile(harness) {
        Some(z) if z.advisor.verfuegbar == Belegt::Ja => z.advisor,
        _ => return Err(Sperre::AdvisorNichtJa),
    };
    if !advisor.anbieter.is_empty() && !advisor.anbieter.contains(&anbieter) {
        return Err(Sperre::AnbieterOhneAdvisor);
    }
    let (Some(r_modell), Some(r_berater)) = (rang(modell), rang(berater)) else {
        return Err(Sperre::RangUnbekannt);
    };
    if r_berater < r_modell {
        return Err(Sperre::BeraterNiedriger);
    }
    let Ok(paare) = paare else {
        return Err(Sperre::PaareNichtLesbar);
    };
    if paare
        .iter()
        .any(|p| p.anbieter == anbieter && p.arbeitet == modell && p.beraet == berater)
    {
        Ok(())
    } else {
        Err(Sperre::PaarFehlt)
    }
}

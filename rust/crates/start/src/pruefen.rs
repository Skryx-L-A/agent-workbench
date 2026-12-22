use einstellungen::{Einstellungen, Route, Routenart, Zugriff};

use crate::Fehler;
use crate::form::{Startform, harness_art};

/// One effective entry of `modellklassen` (contract `regelebenen`, section 15.20) as stage 16a reads it: the classes the
/// model of a provider may see. `modell` is `None` for the entry of the provider. With `sichere_vorgabe` the company has no
/// entry for the pair; stage 16a then intersects `klassen` with the safe default of the route (contract `datentor`, addendum
/// A194, point 3): a cloud route never gets the highest class from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modelleintrag {
    /// The provider, with the names of contract `modellwahl`.
    pub anbieter: String,
    /// The model; `None` for the entry of the provider.
    pub modell: Option<String>,
    /// The classes the model may see.
    pub klassen: Vec<String>,
    /// `true` if the company has no entry for the pair.
    pub sichere_vorgabe: bool,
}

/// The effective entries of `modellklassen` for stage 16a. `Err` means the values could not be read (`ebenen.wert_ungueltig`):
/// there is no gate, and every start with a customer is blocked (fail closed).
pub type Modellklassen<'a> = Result<&'a [Modelleintrag], ()>;

/// One pair of the admin for stage 15b: provider of the route, working and advising model (catalogue key `modellpaare` of
/// contract `regelebenen`; contract `modellwahl`, section 10.2).
pub type Modellpaar = modellwahl::paar::Paar;

/// The effective pairs of the admin for stage 15b. `Err` means the values could not be read (`ebenen.wert_ungueltig`); no
/// pair then holds. An empty list allows no pair either (fail closed).
pub type Modellpaare<'a> = Result<&'a [Modellpaar], ()>;

/// Checks a start against the settings file: stages 14 to 18 of contract 1. Stage 16a has no entries of `modellklassen`
/// here, so the gate keeps its safe default; [`pruefen_mit`] passes the entries.
///
/// # Errors
/// Returns `start.route_unbekannt`, `start.modell_route`, `start.kunde_unbekannt`, `start.kunde_route_gesperrt`,
/// `start.harness_route_unvertraeglich` or `start.effort_grenze`, in this order, for the first violated stage.
pub fn pruefen<S: Startform>(
    start: &S,
    einstellungen: &Einstellungen,
) -> Result<Routenart, Fehler> {
    pruefen_mit(start, einstellungen, Ok(&[]))
}

/// [`pruefen`] with the effective entries of `modellklassen` for stage 16a. Stage 15b has no pairs of the admin here, so a
/// start with `berater` never passes; [`pruefen_voll`] passes the pairs.
///
/// # Errors
/// As [`pruefen`]; entries that cannot be read, or that the gate refuses, give `start.kunde_route_gesperrt` for a start
/// with a customer.
pub fn pruefen_mit<S: Startform>(
    start: &S,
    einstellungen: &Einstellungen,
    modellklassen: Modellklassen<'_>,
) -> Result<Routenart, Fehler> {
    pruefen_voll(start, einstellungen, modellklassen, Ok(&[]))
}

/// [`pruefen_mit`] with the effective pairs of the admin for stage 15b (contract `modellwahl`, section 10.3).
///
/// Stage 15b, after stage 15 and before stage 16a: a start with `berater` must pass rule 10.3 with its harness, the provider
/// of its route, its model and its adviser. `claude` has the provider `anthropic` only at a route whose key is bound to
/// [`ANTHROPIC_HOST`] (contract `modellwahl`, M18); at every other route its start with `berater` ends with
/// `modellwahl.paar_ungueltig` (`anbieter_ohne_advisor`), and every other harness has no advisor (`advisor_nicht_ja`).
///
/// # Errors
/// As [`pruefen_mit`]; a pair that breaks rule 10.3 gives `modellwahl.paar_ungueltig` or `modellwahl.paar_nicht_erlaubt`.
pub fn pruefen_voll<S: Startform>(
    start: &S,
    einstellungen: &Einstellungen,
    modellklassen: Modellklassen<'_>,
    modellpaare: Modellpaare<'_>,
) -> Result<Routenart, Fehler> {
    let route = einstellungen
        .route(start.route())
        .ok_or(Fehler::RouteUnbekannt)?;
    if route
        .modell()
        .is_some_and(|modell| modell != start.modell())
    {
        return Err(Fehler::ModellRoute);
    }
    if let Some(berater) = start.berater() {
        // without a provider the empty text stands for it; no advisor names it
        modellwahl::paar::pruefen(
            start.harness(),
            anbieter(start.harness(), route).unwrap_or_default(),
            start.modell(),
            berater,
            modellpaare,
        )
        .map_err(Fehler::Paar)?;
    }
    if start
        .kunde()
        .is_some_and(|kunde| einstellungen.kunde(kunde).is_none())
    {
        return Err(Fehler::KundeUnbekannt);
    }
    if let Some(kunde) = start.kunde() {
        kunde_route(start, einstellungen, route, kunde, modellklassen)?;
    }
    let art = harness_art(start.harness()).ok_or(Fehler::HarnessUnbekannt)?;
    if art != route.art() {
        return Err(Fehler::HarnessRouteUnvertraeglich);
    }
    let erlaubt = einstellungen.efforts(start.harness(), start.route(), start.modell());
    let in_grenze = match gewaehlt(start, einstellungen) {
        // without a model the CLI sends its own effort: valid only while no effort can be chosen
        _ if start.modell_waehlt_cli() => erlaubt.is_empty(),
        // a left-out effort is checked as what the CLI then sends: valid while no effort can be chosen or that one is allowed
        Some(EFFORT_WEGLASSEN) => erlaubt.is_empty() || erlaubt.contains(&COPILOT_OHNE_OPTION),
        Some(effort) => erlaubt.contains(&effort),
        // the fallback stands for a start without an effort: valid while no effort can be chosen
        None => rueckfall(start.harness())
            .is_none_or(|effort| erlaubt.is_empty() || erlaubt.contains(&effort)),
    };
    if !in_grenze {
        return Err(Fehler::EffortGrenze);
    }
    Ok(art)
}

/// Stage 16a: a start with a customer asks the gate `darf` (contract 3 with the addendum A194) for a unit of this
/// customer, which has the highest class (rule D5), on the route, provider and model of the start. Settings or entries of
/// `modellklassen` the gate refuses give no gate and so no start (fail closed). A start without a customer is not asked.
fn kunde_route<S: Startform>(
    start: &S,
    einstellungen: &Einstellungen,
    route: &Route,
    kunde: &str,
    modellklassen: Modellklassen<'_>,
) -> Result<(), Fehler> {
    tor_urteil(
        tor_vorgabe(einstellungen, route.art(), modellklassen),
        start,
        kunde,
        anbieter(start.harness(), route),
    )
}

/// The settings of the gate for stage 16a: the translation of the settings file with the entries of `modellklassen`.
/// Entries that could not be read count as settings the gate refuses.
fn tor_vorgabe(
    einstellungen: &Einstellungen,
    art: Routenart,
    modellklassen: Modellklassen<'_>,
) -> Result<datentor::Vorgabe, datentor::einst::EinstFehler> {
    let unlesbar = datentor::einst::EinstFehler::Vorgabe(datentor::VorgabeFehler::KlassenLeer);
    let e = modellklassen.map_err(|()| unlesbar)?;
    datentor::einst::vorgabe_aus(einstellungen)?
        .mit_modellklassen(eintraege(e, einstellungen.klassen(), art))
        .map_err(datentor::einst::EinstFehler::Vorgabe)
}

/// The entries for the gate. An entry with `sichere_vorgabe` loses the highest class on a cloud route: the company did not
/// widen it, so a lower level can only narrow the safe default (contract `regelebenen`, section 15.20).
fn eintraege(
    e: &[Modelleintrag],
    klassen: &[String],
    art: Routenart,
) -> Vec<datentor::Modellklassen> {
    let hoechste = klassen.last();
    e.iter()
        .map(|m| datentor::Modellklassen {
            anbieter: m.anbieter.clone(),
            modell: m.modell.clone(),
            klassen: m
                .klassen
                .iter()
                .filter(|k| !(m.sichere_vorgabe && art == Routenart::Cloud && Some(*k) == hoechste))
                .cloned()
                .collect(),
        })
        .collect()
}

/// The answer of stage 16a for the settings of the gate as the translation gave them; a refusal of the settings
/// blocks the start like a `darf: false` (fail closed).
fn tor_urteil<S: Startform>(
    vorgabe: Result<datentor::Vorgabe, datentor::einst::EinstFehler>,
    start: &S,
    kunde: &str,
    anbieter: Option<&str>,
) -> Result<(), Fehler> {
    let Ok(vorgabe) = vorgabe else {
        return Err(Fehler::KundeRouteGesperrt(datentor::Grund::RouteOhneKlasse));
    };
    // the recipients of the start: the working model and, with `berater`, the advising one (addendum A199; contract
    // `modellwahl`, section 10.5); the gate allows only if every recipient may see the class
    let mut empfaenger = vec![datentor::Modellbezug {
        anbieter,
        modell: (!start.modell_waehlt_cli()).then(|| start.modell()),
        rolle: datentor::Rolle::Arbeitet,
    }];
    if let Some(berater) = start.berater() {
        empfaenger.push(datentor::Modellbezug {
            anbieter,
            modell: Some(berater),
            rolle: datentor::Rolle::Beraet,
        });
    }
    // the start asks for content of its customer at the highest class, never with a unit without a class: the gate blocks
    // a unit without a class (contract 3, addendum of 18.12.2026), and the customer no longer lifts the class
    let hoechste = vorgabe.klassen().last().map(String::as_str);
    let antwort = datentor::darf_modell(
        &vorgabe,
        &datentor::Einheit { klasse: hoechste },
        Some(start.route()),
        Some(kunde),
        &empfaenger,
    );
    if antwort.darf() {
        Ok(())
    } else {
        Err(Fehler::KundeRouteGesperrt(antwort.grund))
    }
}

/// The host of the provider `anthropic`: Claude Code sends every request to the model there (contract 1,
/// "Konfigurationsorte von claude").
pub const ANTHROPIC_HOST: &str = "api.anthropic.com";

/// The provider of a harness at `route`, with the names of contract `modellwahl` (section 1): `copilot` for the target of
/// the holder, `wb-lokal` for the local server of the route, `anthropic` for `claude` at a route that binds its key to
/// [`ANTHROPIC_HOST`]; `None` where that contract names none (the gate then takes the strictest selection).
fn anbieter(harness: &str, route: &Route) -> Option<&'static str> {
    let anthropic = || {
        route.netzziele().iter().any(|z| {
            z.host() == ANTHROPIC_HOST && z.zugriff() == Zugriff::KopfEinsetzen && z.schluessel()
        })
    };
    match harness {
        "copilot" => Some("copilot"),
        "pi" | "opencode" => Some("wb-lokal"),
        "claude" if anthropic() => Some("anthropic"),
        _ => None,
    }
}

/// The effort "Lauf starten" passes on to the harness (contract 1, "Effort immer ausdrücklich"; decision of the
/// orchestrator, 28 November 2026): the `effort` of the start; without one the default of the admins for harness, route and
/// model (contract 2, `effort.grenzen[].vorgabe`); without that `none` for `copilot`, and `None` for every other
/// harness. A start without a model (contract 1, "copilot ohne Modell") passes on no effort at all, not even `none`. Reason: without an option the Copilot CLI sends `medium` itself, so the limit must see what is really sent.
/// A start with the effort [`EFFORT_WEGLASSEN`] (contract 1, "Effort weglassen") passes on no effort either.
/// [`pruefen`] checks the same value in stage 18.
#[must_use]
pub fn effort<'a, S: Startform>(start: &'a S, einstellungen: &'a Einstellungen) -> Option<&'a str> {
    if start.modell_waehlt_cli() || start.effort() == Some(EFFORT_WEGLASSEN) {
        return None;
    }
    gewaehlt(start, einstellungen).or_else(|| rueckfall(start.harness()))
}

/// The effort of the line `lauf.harness` (contract 1, "Effort weglassen"): [`EFFORT_WEGLASSEN`] for a start that leaves
/// the effort out, so the line shows the form; otherwise the effort passed on ([`effort`]).
#[must_use]
pub fn effort_angabe<'a, S: Startform>(
    start: &'a S,
    einstellungen: &'a Einstellungen,
) -> Option<&'a str> {
    if start.effort() == Some(EFFORT_WEGLASSEN) {
        return Some(EFFORT_WEGLASSEN);
    }
    effort(start, einstellungen)
}

/// The effort of the start, or else the default of the admins.
fn gewaehlt<'a, S: Startform>(start: &'a S, einstellungen: &'a Einstellungen) -> Option<&'a str> {
    start
        .effort()
        .or_else(|| einstellungen.effort_vorgabe(start.harness(), start.route(), start.modell()))
}

/// The effort of a harness without an effort and without a default: `none` for `copilot`, whose CLI then sends no
/// effort at all (measured with 1.0.88 and 1.0.117).
fn rueckfall(harness: &str) -> Option<&'static str> {
    (harness == "copilot").then_some(COPILOT_RUECKFALL)
}

/// The effort `copilot` gets without an effort and without a default.
pub const COPILOT_RUECKFALL: &str = "none";

/// The value of `effort` that leaves the effort out (contract 1, "Effort weglassen"; decision of the orchestrator,
/// 28.11.2026): only for `copilot` with a model; the argv then carries `--model <modell>` and no `--reasoning-effort`.
/// It is no effort value of any harness, so stage 13a refuses it for every other harness.
pub const EFFORT_WEGLASSEN: &str = "weglassen";

/// The effort the Copilot CLI sends itself without `--reasoning-effort` (contract 1, "Effort weglassen"; decision of the
/// orchestrator, 28.11.2026): `medium`, measured with CLI 1.0.88 and an account (request `reasoning_effort: medium`). Stage 18
/// checks [`EFFORT_WEGLASSEN`] as this value; a new measurement changes it here and in `spec/start/bau-faelle.py`.
pub const COPILOT_OHNE_OPTION: &str = "medium";

#[cfg(test)]
mod tests {
    use super::tor_urteil;
    use crate::Fehler;

    const EINST: &str = r#"{"fassung":1,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten",
        "routen":[{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten"}],
        "kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],
        "kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;
    const START: &[u8] = br#"{"fassung":1,"harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"/home/beispiel/projekt"}"#;
    // The working folder of the starts is a POSIX path; the gate does not look at it, so the starts are read with the POSIX
    // rule on every host (under Windows the rule of the host refuses the path with `OrdnerUngueltig`).
    const POSIX: crate::Pfadform = crate::Pfadform::Posix;
    const START_BERATER: &[u8] = br#"{"fassung":2,"harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"/home/beispiel/projekt","effort":null,"name":null,"berater":"qwen3:32b"}"#;

    // Stage 16a, fail closed: settings the gate refuses block the start. No loadable settings file reaches this branch
    // today (the loader refuses what the gate refuses), so the test hands the refusal in directly.
    #[test]
    fn settings_the_gate_refuses_block_the_start() {
        let start = crate::lesen_anfrage_nach(START, POSIX).expect("start");
        let einst = einstellungen::lesen(EINST.as_bytes()).expect("settings");
        // control: the same start passes with the gate built from these settings
        assert_eq!(
            tor_urteil(
                datentor::einst::vorgabe_aus(&einst),
                &start,
                "k-beispiel",
                Some("wb-lokal")
            ),
            Ok(())
        );
        for fehler in [
            datentor::einst::EinstFehler::ArtUnbekannt,
            datentor::einst::EinstFehler::Vorgabe(datentor::VorgabeFehler::KlassenLeer),
        ] {
            assert_eq!(
                tor_urteil(Err(fehler), &start, "k-beispiel", Some("wb-lokal")),
                Err(Fehler::KundeRouteGesperrt(datentor::Grund::RouteOhneKlasse))
            );
        }
    }
    // Stage 16a with an adviser asks with two recipients: the adviser needs the class as well (contract `modellwahl`,
    // section 10.5). Stage 15b blocks every such start of `pi`, so the test hands the start to the gate directly.
    #[test]
    fn the_adviser_is_a_second_recipient_of_the_gate() {
        let einst = einstellungen::lesen(EINST.as_bytes()).expect("settings");
        let eintrag = |modell: &str, klassen: &[&str]| datentor::Modellklassen {
            anbieter: "wb-lokal".to_owned(),
            modell: Some(modell.to_owned()),
            klassen: klassen.iter().map(|k| (*k).to_owned()).collect(),
        };
        let vorgabe = |eintraege: Vec<datentor::Modellklassen>| {
            datentor::einst::vorgabe_aus(&einst)
                .expect("gate")
                .mit_modellklassen(eintraege)
                .map_err(datentor::einst::EinstFehler::Vorgabe)
        };
        let nur_arbeitend = || {
            vec![
                eintrag("qwen3:8b", &["kundendaten"]),
                eintrag("qwen3:32b", &[]),
            ]
        };
        let beide = || {
            vec![
                eintrag("qwen3:8b", &["kundendaten"]),
                eintrag("qwen3:32b", &["kundendaten"]),
            ]
        };
        let ohne = crate::lesen_anfrage_nach(START, POSIX).expect("start");
        let mit = crate::lesen_anfrage_nach(START_BERATER, POSIX).expect("start with adviser");
        assert_eq!(
            tor_urteil(
                vorgabe(nur_arbeitend()),
                &ohne,
                "k-beispiel",
                Some("wb-lokal")
            ),
            Ok(())
        );
        assert_eq!(
            tor_urteil(
                vorgabe(nur_arbeitend()),
                &mit,
                "k-beispiel",
                Some("wb-lokal")
            ),
            Err(Fehler::KundeRouteGesperrt(
                datentor::Grund::KlasseNichtFuerModell
            ))
        );
        assert_eq!(
            tor_urteil(vorgabe(beide()), &mit, "k-beispiel", Some("wb-lokal")),
            Ok(())
        );
    }

    // The provider of `claude` comes from the target the key of the route is bound to, and only from this one host.
    #[test]
    fn claude_has_its_provider_only_at_the_bound_target_of_anthropic() {
        let einst = |netzziele: &str| {
            let text = format!(
                r#"{{"fassung":2,"klassen":["a"],"vorgabestufe":"a","routen":[{{"schluessel":"c","art":"cloud","klasse":"a","netzziele":[{netzziele}]}}],"kunden":[],"kundendaten_an_cloud":{{"vorgabe":"nie","freigaben":[]}}}}"#
            );
            einstellungen::lesen(text.as_bytes()).expect("settings")
        };
        let ziel = |host: &str, schluessel: bool| {
            format!(
                r#"{{"host":"{host}","port":443,"zugriff":"kopf-einsetzen","schluessel":{schluessel},"pfade":[{{"methode":"POST","pfad":"/v1/messages"}}]}}"#
            )
        };
        let anbieter = |harness: &str, netzziele: &str| {
            super::anbieter(harness, einst(netzziele).route("c").expect("route"))
        };
        let echt = ziel("api.anthropic.com", true);
        assert_eq!(anbieter("claude", &echt), Some("anthropic"));
        let zwei = format!("{},{echt}", ziel("telemetry.cloud.example", false));
        assert_eq!(anbieter("claude", &zwei), Some("anthropic"));
        for falsch in [
            ziel("api.cloud.example", true),
            ziel("api.anthropic.com.cloud.example", true),
            format!(
                "{},{}",
                ziel("api.cloud.example", true),
                ziel("api.anthropic.com", false)
            ),
            String::new(),
        ] {
            assert_eq!(anbieter("claude", &falsch), None, "{falsch}");
        }
        assert_eq!(anbieter("copilot", &echt), Some("copilot"));
        assert_eq!(anbieter("pi", &echt), Some("wb-lokal"));
        assert_eq!(anbieter("codex", &echt), None);
    }

    // Stage 15b without pairs of the admin: not even a pair the harness would carry is allowed, and pi has no adviser.
    #[test]
    fn no_start_of_pi_with_an_adviser_passes_stage_15b() {
        let einst = einstellungen::lesen(EINST.as_bytes()).expect("settings");
        let mit = crate::lesen_anfrage_nach(START_BERATER, POSIX).expect("start with adviser");
        assert_eq!(
            crate::pruefen(&mit, &einst),
            Err(Fehler::Paar(modellwahl::paar::Sperre::AdvisorNichtJa))
        );
        let ohne = crate::lesen_anfrage_nach(START, POSIX).expect("start");
        assert!(crate::pruefen(&ohne, &einst).is_ok());
    }
}

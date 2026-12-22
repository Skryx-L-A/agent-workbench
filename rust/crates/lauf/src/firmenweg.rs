//! The two model paths of a company customer (contract 8, part E, `rust/spec/modellweg/firmenwege.md`): the test account
//! over the mode `kopf-einsetzen` and an OpenAI-compatible gateway of the company over the mode `openai-lokal`.
//!
//! A pure check: it opens no file, starts no child and touches no network. It maps a route of the settings (contract 2) to
//! one of the two paths and gives exactly one fixed diagnosis of section E4 when the path cannot be taken. There is no
//! fallback from one path to the other (A13): a diagnosis ends the choice, fail closed.

use einstellungen::{Einstellungen, Route, Routenart, Schema, Zugriff};

/// The model host of the plan Business (contract 2, section "Plan Business").
pub const BUSINESS_HOST: &str = "api.business.githubcopilot.com";

/// The telemetry hosts of both plans (contract 2, section "Plan Business"). A company path carries none of them (section E1,
/// addendum of 18.12.2026: telemetry off).
pub const TELEMETRIE_HOSTS: [&str; 2] = [
    "telemetry.business.githubcopilot.com",
    "telemetry.individual.githubcopilot.com",
];

/// One of the two paths of section E1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weg {
    /// `copilot-business`: a cloud route with the model host of the plan Business, key bound, `kopf-einsetzen`.
    CopilotBusiness,
    /// `firmen-gateway`: a local route with an `https` target.
    FirmenGateway,
}

impl Weg {
    /// The identifier of section E1.
    #[must_use]
    pub fn kennung(self) -> &'static str {
        match self {
            Self::CopilotBusiness => "copilot-business",
            Self::FirmenGateway => "firmen-gateway",
        }
    }

    /// The mode of the model path that carries this path (contract 8, section 2).
    #[must_use]
    pub fn betriebsart(self) -> &'static str {
        match self {
            Self::CopilotBusiness => "kopf-einsetzen",
            Self::FirmenGateway => "openai-lokal",
        }
    }
}

/// A route that is a company path, with its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Firmenweg {
    /// The key of the route.
    pub route: String,
    /// The path of section E1.
    pub weg: Weg,
}

/// What the choice reads besides the settings: whether the holder of the person holds the key of the gateway, and the
/// answer of the firm on the local CA (contract 1, configuration `lauf.json`).
#[derive(Debug, Clone, Copy)]
pub struct Lage<'a> {
    /// Whether the store of the holder of the person has a file `anmeldung.gateway` (section E3; the caller measures it with
    /// `fstat`, never the content; addendum of 18.12.2026, alt: the key files of the configuration).
    pub gateway_angemeldet: bool,
    /// The value of `ca_zulassung`.
    pub ca_zulassung: &'a str,
}

/// The fixed diagnoses of section E4, in the order of their stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Diagnose {
    /// Stage 1: the route is not in the settings.
    RouteUnbekannt,
    /// Stage 2: the route matches no row of section E1.
    KeinFirmenweg,
    /// Stage 2a: the test account, a target of the route reaches telemetry (addendum of 18.12.2026).
    TelemetrieOffen,
    /// Stage 2b: the gateway, the target is an address instead of a name (addendum of 18.12.2026).
    ZielAdresse,
    /// Stage 3: the test account, `ca_zulassung` is `offen`.
    CaOffen,
    /// Stage 4: the test account, `ca_zulassung` is neither `zugelassen` nor `offen`.
    CaAbgelehnt,
    /// Stage 5: the gateway, the holder holds no key for it (addendum of 18.12.2026; alt: no key file for the route).
    SchluesselFehlt,
}

impl Diagnose {
    /// The code of section E4.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::RouteUnbekannt => "fw.route_unbekannt",
            Self::KeinFirmenweg => "fw.kein_firmenweg",
            Self::TelemetrieOffen => "fw.telemetrie_offen",
            Self::ZielAdresse => "fw.ziel_adresse",
            Self::CaOffen => "fw.ca_offen",
            Self::CaAbgelehnt => "fw.ca_abgelehnt",
            Self::SchluesselFehlt => "fw.schluessel_fehlt",
        }
    }

    /// The fixed sentence of section E4: ASCII, without a path, a host, a key or a name.
    #[must_use]
    pub fn satz(self) -> &'static str {
        match self {
            Self::RouteUnbekannt => "Route nicht in den Einstellungen",
            Self::KeinFirmenweg => "Route ist kein Firmenweg",
            Self::TelemetrieOffen => "Telemetrie-Ziel in der Route, Admin streicht es",
            Self::ZielAdresse => "Gateway nur ueber einen Namen, nicht per IP",
            Self::CaOffen => "Lokale CA nicht zugelassen, Admin fragen",
            Self::CaAbgelehnt => "Lokale CA abgelehnt",
            Self::SchluesselFehlt => "Kein Schluessel fuer das Gateway beim Halter",
        }
    }

    /// The line `<code>: <satz>` without a line end.
    #[must_use]
    pub fn zeile(self) -> String {
        format!("{}: {}", self.code(), self.satz())
    }
}

/// The path of one route, or `None` when the route is no company path (section E1).
#[must_use]
pub fn weg_der_route(route: &Route) -> Option<Weg> {
    match route.art() {
        Routenart::Lokal => route
            .ziel()
            .filter(|z| z.schema() == Schema::Https)
            .map(|_| Weg::FirmenGateway),
        Routenart::Cloud => route
            .netzziele()
            .iter()
            .any(|n| {
                n.host() == BUSINESS_HOST
                    && n.port() == 443
                    && n.zugriff() == Zugriff::KopfEinsetzen
                    && n.schluessel()
                    && !n.ist_unterdomaene()
            })
            .then_some(Weg::CopilotBusiness),
        _ => None,
    }
}

/// Every route that is a company path, in the order of the file (section E3).
#[must_use]
pub fn wege(einstellungen: &Einstellungen) -> Vec<Firmenweg> {
    einstellungen
        .routen()
        .iter()
        .filter_map(|r| {
            weg_der_route(r).map(|weg| Firmenweg {
                route: r.schluessel().to_owned(),
                weg,
            })
        })
        .collect()
}

/// The path of the route the start names, or the first fitting diagnosis of section E4.
///
/// # Errors
/// The diagnosis of the first stage of section E4 that applies.
pub fn waehle(
    einstellungen: &Einstellungen,
    route: &str,
    lage: Lage<'_>,
) -> Result<Firmenweg, Diagnose> {
    let r = einstellungen.route(route).ok_or(Diagnose::RouteUnbekannt)?;
    let weg = pruefe_route(r, lage)?.ok_or(Diagnose::KeinFirmenweg)?;
    Ok(Firmenweg {
        route: route.to_owned(),
        weg,
    })
}

/// The check of one route as "Lauf starten" calls it before the model path (section E7, E-2): `Ok(None)` for a route that is
/// no company path (it starts as before), `Ok(Some(weg))` for a company path that may start, else stages 3 to 5 of section E4.
///
/// # Errors
/// The diagnosis of the first stage of stages 3 to 5 of section E4 that applies.
pub fn pruefe_route(route: &Route, lage: Lage<'_>) -> Result<Option<Weg>, Diagnose> {
    let Some(weg) = weg_der_route(route) else {
        return Ok(None);
    };
    match weg {
        Weg::CopilotBusiness if route.netzziele().iter().any(ist_telemetrie) => {
            return Err(Diagnose::TelemetrieOffen);
        }
        Weg::FirmenGateway if route.ziel().is_some_and(|z| ist_adresse(z.host())) => {
            return Err(Diagnose::ZielAdresse);
        }
        _ => {}
    }
    match weg {
        Weg::CopilotBusiness => match lage.ca_zulassung {
            "zugelassen" => {}
            "offen" => return Err(Diagnose::CaOffen),
            _ => return Err(Diagnose::CaAbgelehnt),
        },
        Weg::FirmenGateway => {
            if !lage.gateway_angemeldet {
                return Err(Diagnose::SchluesselFehlt);
            }
        }
    }
    Ok(Some(weg))
}

/// Whether a target reaches telemetry: a telemetry host itself, a subdomain form that covers one, or a path rule
/// `/telemetry` (or below it) at any host.
fn ist_telemetrie(n: &einstellungen::Netzziel) -> bool {
    let host = n.host();
    let deckt = |t: &str| {
        if n.ist_unterdomaene() {
            host.strip_prefix('*').is_some_and(|rest| t.ends_with(rest))
        } else {
            t == host
        }
    };
    TELEMETRIE_HOSTS.iter().any(|t| deckt(t))
        || n.pfade()
            .iter()
            .any(|p| p.pfad() == "/telemetry" || p.pfad().starts_with("/telemetry/"))
}

/// Whether the host of a target is an address and not a name: an IPv4 address (contract 2 admits no other) or any form
/// with a colon or brackets, digits and dots only otherwise.
fn ist_adresse(host: &str) -> bool {
    host.contains(':')
        || host.starts_with('[')
        || (!host.is_empty() && host.bytes().all(|c| c.is_ascii_digit() || c == b'.'))
}

/// The state of every company path of the settings for the note of `werkbank-pruefen` (section E7, E-2): the key of the route
/// and either the identifier of section E1 or the code of section E4, in the order of the file.
#[must_use]
pub fn stand(einstellungen: &Einstellungen, lage: Lage<'_>) -> Vec<(String, &'static str)> {
    einstellungen
        .routen()
        .iter()
        .filter_map(|r| match pruefe_route(r, lage) {
            Ok(None) => None,
            Ok(Some(w)) => Some((r.schluessel().to_owned(), w.kennung())),
            Err(d) => Some((r.schluessel().to_owned(), d.code())),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Stand-ins only: settings in memory, an example host of the reserved domain `example`, no real service and no key.
    const KOPF: &str = r#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten", "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}, "routen": ["#;

    const BUSINESS: &str = r#"{"schluessel": "copilot", "art": "cloud", "klasse": "intern", "netzziele": [
 {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
  "pfade": [{"methode": "GET", "pfad": "/models"}, {"methode": "POST", "pfad": "/chat/completions"}]},
 {"host": "telemetry.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
  "pfade": [{"methode": "POST", "pfad": "/telemetry"}]}]}"#;

    const INDIVIDUAL: &str = r#"{"schluessel": "copilot", "art": "cloud", "klasse": "intern", "netzziele": [
 {"host": "api.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
  "pfade": [{"methode": "GET", "pfad": "/models"}]}]}"#;

    const BUSINESS_OHNE_SCHLUESSEL: &str = r#"{"schluessel": "copilot", "art": "cloud", "klasse": "intern", "netzziele": [
 {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
  "pfade": [{"methode": "GET", "pfad": "/models"}]}]}"#;

    const BUSINESS_ALLE_UNTERDOMAENEN: &str = r#"{"schluessel": "copilot", "art": "cloud", "klasse": "intern", "netzziele": [
 {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
  "pfade": [{"methode": "POST", "pfad": "/chat/completions"}]},
 {"host": "*.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
  "pfade": [{"methode": "POST", "pfad": "/api/v1/assignments"}]}]}"#;

    const BUSINESS_OHNE_TELEMETRIE: &str = r#"{"schluessel": "copilot", "art": "cloud", "klasse": "intern", "netzziele": [
 {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
  "pfade": [{"methode": "GET", "pfad": "/models"}, {"methode": "POST", "pfad": "/chat/completions"}]},
 {"host": "exp.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
  "pfade": [{"methode": "POST", "pfad": "/api/v1/assignments"}]}]}"#;

    const GATEWAY_IP: &str = r#"{"schluessel": "lokal", "art": "lokal", "klasse": "kundendaten", "ziel": "https://10.20.30.40:8443/v1", "modell": "lokal-beispiel/modell-a", "netzziele": []}"#;

    const OLLAMA: &str = r#"{"schluessel": "lokal", "art": "lokal", "klasse": "kundendaten", "ziel": "http://127.0.0.1:11434/v1", "modell": "beispiel:8b", "netzziele": []}"#;

    const GATEWAY: &str = r#"{"schluessel": "lokal", "art": "lokal", "klasse": "kundendaten", "ziel": "https://gateway.firma.example:8443/v1", "modell": "lokal-beispiel/modell-a", "netzziele": []}"#;

    fn datei(routen: &[&str]) -> Einstellungen {
        let text = format!("{KOPF}{}]}}", routen.join(", "));
        einstellungen::lesen(text.as_bytes()).expect("a valid file of contract 2")
    }

    fn lage(gateway_angemeldet: bool, ca: &str) -> Lage<'_> {
        Lage {
            gateway_angemeldet,
            ca_zulassung: ca,
        }
    }

    #[test]
    fn the_demo_like_file_has_only_copilot_business() {
        let e = datei(&[BUSINESS, OLLAMA]);
        assert_eq!(
            wege(&e),
            vec![Firmenweg {
                route: "copilot".to_owned(),
                weg: Weg::CopilotBusiness
            }]
        );
    }

    #[test]
    fn an_https_target_is_the_company_gateway_in_file_order() {
        let e = datei(&[GATEWAY, BUSINESS]);
        let w = wege(&e);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].route, "lokal");
        assert_eq!(w[0].weg, Weg::FirmenGateway);
        assert_eq!(w[0].weg.betriebsart(), "openai-lokal");
        assert_eq!(w[1].weg, Weg::CopilotBusiness);
        assert_eq!(w[1].weg.betriebsart(), "kopf-einsetzen");
    }

    #[test]
    fn plan_individual_and_an_unbound_business_target_are_no_company_path() {
        assert_eq!(wege(&datei(&[INDIVIDUAL])), Vec::new());
        assert_eq!(wege(&datei(&[BUSINESS_OHNE_SCHLUESSEL])), Vec::new());
        let k = true;
        assert_eq!(
            waehle(&datei(&[INDIVIDUAL]), "copilot", lage(k, "zugelassen")),
            Err(Diagnose::KeinFirmenweg)
        );
        assert_eq!(
            waehle(&datei(&[OLLAMA]), "lokal", lage(k, "zugelassen")),
            Err(Diagnose::KeinFirmenweg)
        );
    }

    #[test]
    fn an_unknown_route_comes_first() {
        let k = false;
        assert_eq!(
            waehle(&datei(&[BUSINESS]), "anders", lage(k, "offen")),
            Err(Diagnose::RouteUnbekannt)
        );
    }

    /// Addendum of 18.12.2026: telemetry off. A telemetry host, a subdomain form over it, and a path `/telemetry` end the
    /// path before the CA; the counter-check without telemetry takes it.
    #[test]
    fn copilot_business_refuses_a_route_that_reaches_telemetry() {
        let k = true;
        for routen in [BUSINESS, BUSINESS_ALLE_UNTERDOMAENEN] {
            let e = datei(&[routen]);
            assert_eq!(
                waehle(&e, "copilot", lage(k, "zugelassen")),
                Err(Diagnose::TelemetrieOffen),
                "{routen}"
            );
            assert_eq!(
                waehle(&e, "copilot", lage(k, "offen")),
                Err(Diagnose::TelemetrieOffen)
            );
        }
        let e = datei(&[BUSINESS_OHNE_TELEMETRIE]);
        assert_eq!(
            waehle(&e, "copilot", lage(k, "zugelassen")).map(|w| w.weg),
            Ok(Weg::CopilotBusiness)
        );
        let pfad = BUSINESS_OHNE_TELEMETRIE.replace("/api/v1/assignments", "/telemetry");
        assert_eq!(
            waehle(&datei(&[&pfad]), "copilot", lage(k, "zugelassen")),
            Err(Diagnose::TelemetrieOffen)
        );
    }

    /// Addendum of 18.12.2026: no access by IP. The counter-check with a name takes the path.
    #[test]
    fn the_gateway_refuses_an_address_as_target() {
        let k = true;
        assert_eq!(
            waehle(&datei(&[GATEWAY_IP]), "lokal", lage(k, "zugelassen")),
            Err(Diagnose::ZielAdresse)
        );
        let leer = false;
        assert_eq!(
            waehle(&datei(&[GATEWAY_IP]), "lokal", lage(leer, "zugelassen")),
            Err(Diagnose::ZielAdresse)
        );
        assert_eq!(
            waehle(&datei(&[GATEWAY]), "lokal", lage(k, "zugelassen")).map(|w| w.weg),
            Ok(Weg::FirmenGateway)
        );
        assert!(ist_adresse("10.20.30.40"));
        assert!(ist_adresse("[::1]"));
        assert!(!ist_adresse("gateway.firma.example"));
        assert!(!ist_adresse("gw1.example"));
    }

    #[test]
    fn copilot_business_needs_the_admitted_ca() {
        let e = datei(&[BUSINESS_OHNE_TELEMETRIE, GATEWAY]);
        let k = true;
        assert_eq!(
            waehle(&e, "copilot", lage(k, "offen")),
            Err(Diagnose::CaOffen)
        );
        assert_eq!(
            waehle(&e, "copilot", lage(k, "abgelehnt")),
            Err(Diagnose::CaAbgelehnt)
        );
        assert_eq!(
            waehle(&e, "copilot", lage(k, "irgendwas")),
            Err(Diagnose::CaAbgelehnt)
        );
        assert_eq!(
            waehle(&e, "copilot", lage(k, "zugelassen")).map(|w| w.weg),
            Ok(Weg::CopilotBusiness)
        );
    }

    #[test]
    fn the_gateway_needs_its_key_with_the_holder_but_not_the_ca() {
        let e = datei(&[GATEWAY]);
        let leer = false;
        assert_eq!(
            waehle(&e, "lokal", lage(leer, "zugelassen")),
            Err(Diagnose::SchluesselFehlt)
        );
        let k = true;
        assert_eq!(
            waehle(&e, "lokal", lage(k, "abgelehnt")),
            Ok(Firmenweg {
                route: "lokal".to_owned(),
                weg: Weg::FirmenGateway
            })
        );
    }

    #[test]
    fn a_route_that_is_no_company_path_passes_the_check_of_the_start() {
        let e = datei(&[OLLAMA]);
        let leer = false;
        let r = e.route("lokal").expect("route");
        assert_eq!(pruefe_route(r, lage(leer, "abgelehnt")), Ok(None));
        let e = datei(&[INDIVIDUAL]);
        let r = e.route("copilot").expect("route");
        assert_eq!(pruefe_route(r, lage(leer, "offen")), Ok(None));
    }

    #[test]
    fn the_state_names_each_company_path_with_its_path_or_its_code() {
        let e = datei(&[BUSINESS_OHNE_TELEMETRIE, GATEWAY]);
        let leer = false;
        assert_eq!(
            stand(&e, lage(leer, "offen")),
            vec![
                ("copilot".to_owned(), "fw.ca_offen"),
                ("lokal".to_owned(), "fw.schluessel_fehlt")
            ]
        );
        let k = true;
        assert_eq!(
            stand(&e, lage(k, "zugelassen")),
            vec![
                ("copilot".to_owned(), "copilot-business"),
                ("lokal".to_owned(), "firmen-gateway")
            ]
        );
        assert_eq!(stand(&datei(&[OLLAMA]), lage(k, "offen")), Vec::new());
    }

    #[test]
    fn every_sentence_is_short_ascii_without_a_path() {
        for d in [
            Diagnose::RouteUnbekannt,
            Diagnose::KeinFirmenweg,
            Diagnose::TelemetrieOffen,
            Diagnose::ZielAdresse,
            Diagnose::CaOffen,
            Diagnose::CaAbgelehnt,
            Diagnose::SchluesselFehlt,
        ] {
            let s = d.satz();
            assert!(s.is_ascii() && !s.contains('/') && s.len() <= 80, "{s}");
            assert!(d.code().starts_with("fw."));
            assert_eq!(d.zeile(), format!("{}: {s}", d.code()));
        }
        assert_eq!(Weg::CopilotBusiness.kennung(), "copilot-business");
        assert_eq!(Weg::FirmenGateway.kennung(), "firmen-gateway");
    }
}

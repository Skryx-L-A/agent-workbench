//! The view of the gate on the settings file of contract 2 (section 2: "Der Lader von Vertrag 2 füllt sie"): one
//! translation for every caller, so that no caller builds a second view. The start check (contract 1, stage 16a) uses it.
//!
//! The entries of the addendum A194 come from the rule catalogue key `modellklassen`, not from the settings file; until
//! the loader of the rule levels hands them over, the block stays empty and the safe default applies (addendum, point 5).

use einstellungen::{Einstellungen, Routenart};

use crate::{Art, Freigabe, Kunde, Route, Vorgabe, VorgabeFehler};

/// Why the settings give no gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EinstFehler {
    /// A route kind this build does not know: refused, never allowed (fail closed).
    ArtUnbekannt,
    /// The gate refused the settings (section 2).
    Vorgabe(VorgabeFehler),
}

/// Builds the settings of the gate from a loaded settings file: classes, default level, routes with kind and class,
/// customers with their lists, the releases of `kundendaten_an_cloud` and the strict classes of `strenge_klassen` (rule D17).
///
/// # Errors
///
/// [`EinstFehler::ArtUnbekannt`] for a route kind other than cloud and local, [`EinstFehler::Vorgabe`] if the gate refuses
/// the settings.
pub fn vorgabe_aus(einst: &Einstellungen) -> Result<Vorgabe, EinstFehler> {
    let mut routen = Vec::new();
    for route in einst.routen() {
        let art = match route.art() {
            Routenart::Cloud => Art::Cloud,
            Routenart::Lokal => Art::Lokal,
            _ => return Err(EinstFehler::ArtUnbekannt),
        };
        routen.push(Route {
            schluessel: route.schluessel().to_owned(),
            art,
            klasse: Some(route.klasse().to_owned()),
        });
    }
    let kunden = einst
        .kunden()
        .iter()
        .map(|kunde| Kunde {
            schluessel: kunde.schluessel().to_owned(),
            erlaubt: kunde.erlaubt().to_vec(),
            verboten: kunde.verboten().to_vec(),
        })
        .collect();
    let freigaben = einst
        .kundendaten_an_cloud()
        .freigaben()
        .iter()
        .map(|freigabe| Freigabe {
            route: freigabe.route().to_owned(),
            kunde: freigabe.kunde().to_owned(),
        })
        .collect();
    Vorgabe::neu(
        einst.klassen().to_vec(),
        Some(einst.vorgabestufe().to_owned()),
        routen,
        kunden,
        freigaben,
    )
    .and_then(|v| v.mit_strengen_klassen(einst.strenge_klassen()))
    .map_err(EinstFehler::Vorgabe)
}

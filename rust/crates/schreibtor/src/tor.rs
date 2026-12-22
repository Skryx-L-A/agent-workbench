//! The decision of the gate: the rules S1 to S18 in the order of the contract (section 4), and the class and the customer of
//! the write (section 5). A pure function: the same settings and the same input give the same answer, and no input panics.

use std::collections::BTreeSet;

use datentor::{Einheit, Vorgabe, darf, wirksam};

use crate::form::{self, Art, Form};
use crate::typen::{
    Ablehnung, Anfrage, Antwort, Bestand, Erbe, Ergebnis, Freigabe, Herkunft, Kontext, Lage,
    Schreiben, Vorbelegung, Werkzeug, Ziel,
};

/// The class a person or the rules chose, or the automatic choice.
#[derive(Clone, Copy)]
enum Wahl<'a> {
    /// The class is computed (section 5).
    Auto,
    /// The class is the one named.
    Klasse(&'a str),
}

/// Decides on a request to write.
///
/// `vorgabe` and `schreiben` are the settings, `kontext` is what the calling program measured, `anfrage` is what the writer
/// sent and `lage` is what the caller read at the moment of the request. The answer says whether the caller may write
/// (`schreiben`), has to ask the decision point first (`freigabe-noetig`, with the tool to ask for), or must not write
/// (`abgelehnt`, with the code of the reason). The gate never lowers a class by itself.
#[must_use]
pub fn entscheide(
    vorgabe: &Vorgabe,
    schreiben: &Schreiben,
    kontext: &Kontext,
    anfrage: &Anfrage,
    lage: &Lage,
) -> Antwort {
    match pruefen(vorgabe, schreiben, kontext, anfrage, lage) {
        Ok(antwort) => antwort,
        Err(grund) => Antwort::abgelehnt(grund),
    }
}

/// The rules in order; the first refusal ends the run.
fn pruefen(
    vorgabe: &Vorgabe,
    schreiben: &Schreiben,
    kontext: &Kontext,
    anfrage: &Anfrage,
    lage: &Lage,
) -> Result<Antwort, Ablehnung> {
    let f = form::pruefen(anfrage).ok_or(Ablehnung::AnfrageUngueltig)?;
    let ziel = f
        .ziel
        .filter(|z| !z.is_empty())
        .ok_or(Ablehnung::ZielFehlt)?;
    if !form::ziel_form(ziel) {
        return Err(Ablehnung::ZielUngueltig);
    }
    let modell = kontext.herkunft == Herkunft::Modell;
    if modell {
        route_pruefen(vorgabe, kontext, &f)?;
    }
    let wahl = wahl_von(modell, &f);
    if !modell && f.klasse.is_none() && schreiben.vorbelegung_mensch == Vorbelegung::Keine {
        return Err(Ablehnung::KlasseWahlFehlt);
    }
    if let Wahl::Klasse(c) = wahl
        && vorgabe.rang(c).is_none()
    {
        return Err(Ablehnung::KlasseUnbekannt);
    }
    if let Some(kd) = f.kunde
        && vorgabe.kunde(kd).is_none()
    {
        return Err(Ablehnung::KundeUnbekannt);
    }
    let bestand = match &lage.ziel {
        Ziel::Neu => None,
        Ziel::Vorhanden(b) => Some(b),
    };
    if modell
        && let Some(b) = bestand
        && !bestand_frei(vorgabe, b, kontext.route.as_deref())
    {
        return Err(Ablehnung::ZielGesperrt);
    }
    bestand_pruefen(&f, bestand)?;
    let alt = bestand.and_then(|b| wirksam(vorgabe, &bestand_einheit(vorgabe, b)).ok());
    let auto = matches!(wahl, Wahl::Auto);
    if auto && bestand.is_some() && alt.is_none() {
        return Err(Ablehnung::BestandOhneKlasse);
    }
    // Dropping the customer of the existing note lowers it, too: the customer no longer raises the class (contract 3,
    // addendum of 18.12.2026), so without this the customer axis would loosen without a reason (section 2a).
    let kunde_weg = bestand.is_some_and(|b| b.kunde.als_text().is_some()) && f.kunde.is_none();
    let senkt = match (wahl, alt) {
        (Wahl::Klasse(neu), Some(alt)) => vorgabe.rang(neu) < vorgabe.rang(alt) || kunde_weg,
        _ => false,
    };
    if senkt && !f.grund {
        return Err(Ablehnung::GrundFehlt);
    }
    if auto && modell && matches!(lage.erbe, Erbe::Unklar | Erbe::Keins) {
        return Err(Ablehnung::ErbeUnklar);
    }
    let (klasse, kunde) = match wahl {
        Wahl::Auto => automatisch(vorgabe, schreiben, modell, ziel, bestand, alt, lage)?,
        Wahl::Klasse(c) => (c.to_owned(), f.kunde.map(str::to_owned)),
    };
    let werkzeug = if senkt {
        Werkzeug::Senken
    } else {
        Werkzeug::Schreiben
    };
    let ergebnis = match &kontext.freigabe {
        Some(fg) => {
            freigabe_pruefen(fg, kontext, modell, &klasse, kunde.as_deref(), werkzeug)?;
            Ergebnis::Schreiben
        }
        None if modell || senkt => Ergebnis::FreigabeNoetig,
        None => Ergebnis::Schreiben,
    };
    Ok(Antwort {
        ergebnis,
        grund: None,
        klasse: Some(klasse),
        kunde,
        klasse_alt: alt.map(str::to_owned),
        werkzeug: (ergebnis == Ergebnis::FreigabeNoetig).then_some(werkzeug),
    })
}

/// S4 and S5, only for a model: the route of the session and the ban on naming a class.
fn route_pruefen(v: &Vorgabe, k: &Kontext, f: &Form<'_>) -> Result<(), Ablehnung> {
    let route = k
        .route
        .as_deref()
        .filter(|r| !r.is_empty())
        .ok_or(Ablehnung::RouteFehlt)?;
    if v.route(route).is_none_or(|r| r.klasse.is_none()) {
        return Err(Ablehnung::RouteOhneKlasse);
    }
    if f.art != Art::Umklassieren && (f.klasse.is_some() || f.kunde_da) {
        return Err(Ablehnung::KlasseNurMensch);
    }
    Ok(())
}

/// The class a request names: a model names one only to reclassify, a person names one or leaves it to the system.
fn wahl_von<'a>(modell: bool, f: &Form<'a>) -> Wahl<'a> {
    if modell && f.art != Art::Umklassieren {
        return Wahl::Auto;
    }
    match f.klasse {
        None | Some("auto") => Wahl::Auto,
        Some(c) => Wahl::Klasse(c),
    }
}

/// S8: `darf` of the contract `datentor` for the note at the target on the route of the session.
fn bestand_frei(v: &Vorgabe, b: &Bestand, route: Option<&str>) -> bool {
    darf(v, &bestand_einheit(v, b), route, b.kunde.als_text()).darf()
}

/// The existing note as the gate sees it after reading it in (contract 3, addendum of 18.12.2026, point 2): its own class;
/// a note without a class gets the `vorgabestufe` here, never in the gate. A class that is no text stays the empty text,
/// which D4 blocks (`bestand-ohne-klasse`, fail closed). The customer does not raise the class.
fn bestand_einheit<'b>(v: &'b Vorgabe, b: &'b Bestand) -> Einheit<'b> {
    Einheit {
        klasse: Some(b.klasse.als_text().unwrap_or_else(|| v.vorgabestufe())),
    }
}

/// S9 and S10: a note must be there or not, and the hash must be the one of the note.
fn bestand_pruefen(f: &Form<'_>, bestand: Option<&Bestand>) -> Result<(), Ablehnung> {
    match (f.art, bestand) {
        (Art::Anlegen, Some(_)) => Err(Ablehnung::ZielVorhanden),
        (Art::Aendern | Art::Umklassieren, None) => Err(Ablehnung::ZielNichtVorhanden),
        (Art::Aendern | Art::Umklassieren, Some(b)) if f.vorher != Some(b.sha256.as_str()) => {
            Err(Ablehnung::StandAbweichend)
        }
        _ => Ok(()),
    }
}

/// True if `ziel` lies under the folder `ordner`: whole segments, so `kunden/o` meets `kunden/o/x.md` and not
/// `kunden/ox/x.md`.
fn unter(ziel: &str, ordner: &str) -> bool {
    ziel.strip_prefix(ordner)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Section 5, the automatic class: the highest of the place, the rules, the recognition, the note itself and, for a model,
/// the inheritance. A class that is not in `klassen` counts as the highest class (fail closed). One customer makes the class
/// the highest; more than one is refused.
fn automatisch(
    v: &Vorgabe,
    s: &Schreiben,
    modell: bool,
    ziel: &str,
    bestand: Option<&Bestand>,
    alt: Option<&str>,
    l: &Lage,
) -> Result<(String, Option<String>), Ablehnung> {
    let mut stufen: Vec<&str> = vec![l.ort.as_deref().unwrap_or_else(|| v.vorgabestufe())];
    for r in &s.regeln {
        if unter(ziel, &r.ordner)
            && r.kennzeichen
                .as_ref()
                .is_none_or(|kz| l.kennzeichen.contains(kz))
        {
            stufen.push(&r.klasse);
        }
    }
    if let Some(c) = &l.erkannt.klasse {
        stufen.push(c);
    }
    let mut kunden: BTreeSet<&str> = l.erkannt.kunden.iter().map(String::as_str).collect();
    if let Some(a) = alt {
        stufen.push(a);
        if let Some(kd) = bestand.and_then(|b| b.kunde.als_text()) {
            kunden.insert(kd);
        }
    }
    if modell && let Erbe::Wert { klasse, kunden: ek } = &l.erbe {
        if let Some(c) = klasse {
            stufen.push(c);
        }
        kunden.extend(ek.iter().map(String::as_str));
    }
    if kunden.len() > 1 {
        return Err(Ablehnung::KundenGemischt);
    }
    let oben = v.klassen().last().map_or("", String::as_str);
    let kunde = kunden.iter().next().map(|kd| (*kd).to_owned());
    let klasse = if kunde.is_some() {
        oben
    } else {
        stufen
            .iter()
            .map(|c| if v.rang(c).is_some() { *c } else { oben })
            .max_by_key(|c| v.rang(c))
            .unwrap_or(oben)
    };
    Ok((klasse.to_owned(), kunde))
}

/// S15 and S18: the second call has to carry exactly what the decision point answered for this result and this tool.
fn freigabe_pruefen(
    fg: &Freigabe,
    k: &Kontext,
    modell: bool,
    klasse: &str,
    kunde: Option<&str>,
    werkzeug: Werkzeug,
) -> Result<(), Ablehnung> {
    if fg.klasse != klasse || fg.kunde.as_deref() != kunde {
        return Err(Ablehnung::ErgebnisAbweichend);
    }
    if fg.werkzeug != werkzeug {
        return Err(Ablehnung::WerkzeugAbweichend);
    }
    if fg.zweite_person {
        return match (&k.person, &k.entscheidend) {
            (Some(p), Some(e)) if p == e => Err(Ablehnung::SelbePerson),
            (Some(_), Some(_)) => Ok(()),
            _ => Err(Ablehnung::ZweitePersonFehlt),
        };
    }
    if !modell {
        if k.entscheidend != k.person {
            return Err(Ablehnung::PersonAbweichend);
        }
    } else if werkzeug == Werkzeug::Senken && k.entscheidend.is_none() {
        return Err(Ablehnung::EntscheidendFehlt);
    }
    Ok(())
}

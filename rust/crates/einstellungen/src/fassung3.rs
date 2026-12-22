//! Version 3 of contract 2 (addendum of 3 and 4 December 2026): the field `leseklassen`, the switches `ziel_oeffentlich` and
//! `protokoll_pfad_voll` of a route, the field `herabstufen`, the field `strenge_klassen` (addendum of 18.12.2026) and the
//! field `geteilte_raeume` (addendum of 21.12.2026).
//!
//! Every rule of version 2 holds unchanged. Each check records the violation it finds in the [`Befund`]; the lowest stage
//! wins at the end. Missing or wrong parts keep a placeholder, and the recorded violation decides.

use crate::Fehler;
use crate::aufbau::{Befund, anzahl, kennung, kennungen, ohne_doppel, pflicht, text, unbekannte};
use crate::json::{Wert, feld};
use crate::typen::{Leseebene, Leseklasse, Route, Routenart, Ziel};

const LESEKLASSE: [&str; 3] = ["ebene", "wer", "klasse"];
const LESEKLASSEN_MAX: usize = 1024;
const SCHALTER_AN: [&str; 1] = ["an"];
const STRENGE_MAX: usize = 16;

/// The optional field `leseklassen`: stages 3, 5, 6, 8, 9, 10, 38 and 39. Stage 12 needs the classes and is checked by
/// [`querverweise`]. Absent means the empty list: nobody has a reading class.
pub(crate) fn leseklassen(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<Leseklasse> {
    let Some(wert) = feld(felder, "leseklassen") else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 0, LESEKLASSEN_MAX, befund);
    let mut eintraege = Vec::new();
    let mut paare = Vec::new();
    for element in elemente {
        match element {
            Wert::Objekt(felder) => {
                let (eintrag, paar) = eintrag_lesen(felder, befund);
                eintraege.push(eintrag);
                paare.push(paar);
            }
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    ohne_doppel(paare.into_iter(), befund);
    eintraege
}

/// One entry and its pair of `ebene` and `wer` as written, which the check for duplicates compares. A level that is no
/// known word keeps the placeholder `gruppe`; the pair keeps the text as written, so the placeholder never makes a duplicate.
fn eintrag_lesen<'a>(
    felder: &'a [(String, Wert)],
    befund: &mut Befund,
) -> (Leseklasse, (&'a str, &'a str)) {
    unbekannte(felder, &LESEKLASSE, befund);
    let ebene_text = text(felder, "ebene", befund);
    let wer = kennung(felder, "wer", befund).unwrap_or_default();
    let klasse = kennung(felder, "klasse", befund).unwrap_or_default();
    let ebene = match ebene_text.map(Leseebene::aus_wert) {
        Some(Some(ebene)) => ebene,
        Some(None) => {
            befund.melde(Fehler::LeseklasseEbene);
            Leseebene::Gruppe
        }
        None => Leseebene::Gruppe,
    };
    if ebene == Leseebene::Nutzer && !ist_pseudonym(wer) {
        befund.melde(Fehler::LeseklassePseudonym);
    }
    let eintrag = Leseklasse {
        ebene,
        wer: wer.to_owned(),
        klasse: klasse.to_owned(),
    };
    (eintrag, (ebene_text.unwrap_or_default(), wer))
}

/// `^ps_[0-9a-f]{32}$`
pub(crate) fn ist_pseudonym(text: &str) -> bool {
    text.strip_prefix("ps_").is_some_and(|rest| {
        rest.len() == 32 && rest.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// Stage 12 of the field: the class of an entry must stand in `klassen`, byte for byte.
pub(crate) fn querverweise(leseklassen: &[Leseklasse], klassen: &[String], befund: &mut Befund) {
    if leseklassen
        .iter()
        .any(|eintrag| !klassen.contains(&eintrag.klasse))
    {
        befund.melde(Fehler::KlasseUnbekannt);
    }
}

/// The optional switch `ziel_oeffentlich` of a route: absent means off. A value that is no boolean is stage 6; `true` at a
/// cloud route or at a local route with an IPv4 target is stage 40, because the switch would reach no name.
pub(crate) fn ziel_oeffentlich(felder: &[(String, Wert)], route: &mut Route, befund: &mut Befund) {
    match feld(felder, "ziel_oeffentlich") {
        None => {}
        Some(Wert::Bool(b)) => route.ziel_oeffentlich = *b,
        Some(_) => befund.melde(Fehler::TypFalsch),
    }
    let mit_adresse = route.ziel.as_ref().is_some_and(Ziel::ist_adresse);
    if route.ziel_oeffentlich && (route.art == Routenart::Cloud || mit_adresse) {
        befund.melde(Fehler::OeffentlichOhneName);
    }
}

/// The optional switch `protokoll_pfad_voll` of a route: absent means off. A value that is no boolean is stage 6 and keeps
/// off. The switch is valid at every route and has no stage of its own: a route without a model path never starts (contract 1,
/// step 7a0), so the switch cannot reach the void at a route that runs.
pub(crate) fn protokoll_pfad_voll(felder: &[(String, Wert)], befund: &mut Befund) -> bool {
    match feld(felder, "protokoll_pfad_voll") {
        None => false,
        Some(Wert::Bool(an)) => *an,
        Some(_) => {
            befund.melde(Fehler::TypFalsch);
            false
        }
    }
}

/// The optional field `herabstufen`: an object with exactly the key `an`, a boolean. Absent means `false`. A file that
/// violates the form keeps `false`.
pub(crate) fn herabstufen(felder: &[(String, Wert)], befund: &mut Befund) -> bool {
    schalter_objekt(felder, "herabstufen", befund)
}

/// The optional field `geteilte_raeume` (addendum of 21.12.2026): the same form as `herabstufen`, an object with exactly
/// the key `an`, a boolean. Absent means `false`; stages 3, 5 and 6.
pub(crate) fn geteilte_raeume(felder: &[(String, Wert)], befund: &mut Befund) -> bool {
    schalter_objekt(felder, "geteilte_raeume", befund)
}

/// A switch in the form of an object with exactly the key `an`, a boolean. Absent or a violated form keeps `false`.
fn schalter_objekt(felder: &[(String, Wert)], name: &str, befund: &mut Befund) -> bool {
    let Some(wert) = feld(felder, name) else {
        return false;
    };
    let Wert::Objekt(objekt) = wert else {
        befund.melde(Fehler::TypFalsch);
        return false;
    };
    unbekannte(objekt, &SCHALTER_AN, befund);
    match pflicht(objekt, "an", befund) {
        None => false,
        Some(Wert::Bool(an)) => *an,
        Some(_) => {
            befund.melde(Fehler::TypFalsch);
            false
        }
    }
}

/// The optional field `strenge_klassen` (addendum of 18.12.2026, separate highest class): a list of 0 to 16 classes without a
/// duplicate; stages 3, 6, 8, 9 and 10. Absent means an empty list. Stage 12 and stage 49 need the classes and the routes and
/// are checked by [`strenge_querverweise`].
pub(crate) fn strenge_klassen(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<String> {
    let Some(wert) = feld(felder, "strenge_klassen") else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 0, STRENGE_MAX, befund);
    let namen = kennungen(elemente, befund);
    ohne_doppel(namen.iter(), befund);
    namen
}

/// Stage 12 for `strenge_klassen` (every class in `klassen`) and stage 49: a route whose class is a strict class must be
/// local, and its target must not be the workstation itself (a host of 127.0.0.0/8 or `localhost`). A local route without a
/// target is the workstation as well.
pub(crate) fn strenge_querverweise(
    strenge: &[String],
    klassen: &[String],
    routen: &[Route],
    befund: &mut Befund,
) {
    if strenge.iter().any(|k| !klassen.contains(k)) {
        befund.melde(Fehler::KlasseUnbekannt);
    }
    for route in routen.iter().filter(|r| strenge.contains(&r.klasse)) {
        let arbeitsplatz = route
            .ziel
            .as_ref()
            .is_none_or(|z| ist_arbeitsplatz(&z.host));
        if route.art != Routenart::Lokal || arbeitsplatz {
            befund.melde(Fehler::StrengeRoute);
        }
    }
}

/// Whether a host names the workstation itself: an address of 127.0.0.0/8, `localhost` or a name under `localhost`, case
/// ignored.
fn ist_arbeitsplatz(host: &str) -> bool {
    let klein = host.to_ascii_lowercase();
    let schleife = klein
        .split('.')
        .map(str::parse::<u8>)
        .collect::<Result<Vec<_>, _>>()
        .is_ok_and(|teile| teile.len() == 4 && teile[0] == 127);
    schleife || klein == "localhost" || klein.ends_with(".localhost")
}

#[cfg(test)]
mod tests {
    use super::{ist_pseudonym, protokoll_pfad_voll};
    use crate::aufbau::Befund;
    use crate::json::Wert;

    fn schalter(wert: Option<Wert>) -> bool {
        let mut felder = vec![("schluessel".to_owned(), Wert::Text("l".to_owned()))];
        if let Some(wert) = wert {
            felder.push(("protokoll_pfad_voll".to_owned(), wert));
        }
        protokoll_pfad_voll(&felder, &mut Befund::default())
    }

    #[test]
    fn the_switch_protokoll_pfad_voll_is_on_only_for_true() {
        assert!(schalter(Some(Wert::Bool(true))));
        assert!(!schalter(Some(Wert::Bool(false))));
        assert!(!schalter(None));
        // a value of the wrong type keeps off; the error is stage 6 (outside tests)
        for wert in [
            Wert::Null,
            Wert::Text("true".to_owned()),
            Wert::Ganzzahl("1".to_owned()),
            Wert::Kommazahl("1.0".to_owned()),
            Wert::Liste(vec![Wert::Bool(true)]),
            Wert::Objekt(Vec::new()),
        ] {
            assert!(!schalter(Some(wert)));
        }
    }

    #[test]
    fn the_pseudonym_has_the_form_of_the_contract() {
        let gut = format!("ps_{}", "0123456789abcdef".repeat(2));
        assert!(ist_pseudonym(&gut));
        assert!(!ist_pseudonym(&gut[..gut.len() - 1]));
        assert!(!ist_pseudonym(&format!("{gut}0")));
        assert!(!ist_pseudonym(&gut.to_uppercase()));
        assert!(!ist_pseudonym(&gut.replacen("ps_", "pt_", 1)));
        assert!(!ist_pseudonym(&format!("ps_{}g", "0".repeat(31))));
        assert!(!ist_pseudonym(&format!("ps_{}/", "0".repeat(31))));
        assert!(!ist_pseudonym(&format!("ps_{}`", "a".repeat(31))));
        assert!(!ist_pseudonym(&format!("ps_{}:", "0".repeat(31))));
        assert!(ist_pseudonym(&format!("ps_{}", "f".repeat(32))));
        assert!(!ist_pseudonym(&"0".repeat(35)));
        assert!(!ist_pseudonym(""));
    }
}

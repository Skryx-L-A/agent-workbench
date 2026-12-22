//! Textnormalisierung für die Hash-Kandidaten und die Herkunftsgleichheit (`paare.normalisiere`,
//! `paare.norm_hash`, `paare.gleiche_herkunft`).

use formate::kette::sha256_hex;

use crate::python::text::{casefold, leerraum_vereinheitlichen, strip};
use crate::regeln::dokument::Dokument;
use crate::vertrag::wert::Wert;

/// D27 bewahrt Zeichen, Einheiten, Zeilen und Tabellen; ausgeschaltet bleibt V23 bytegleich.
pub fn normalisiere(text: &str, sicher: bool) -> String {
    if sicher {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let zeilen: Vec<&str> = text.split('\n').map(|z| z.trim_end_matches(' ')).collect();
        return zeilen.join("\n").trim_matches('\n').to_owned();
    }
    let ohne: String = casefold(text)
        .chars()
        .filter(|z| !"*_#>`|~-=".contains(*z))
        .collect();
    leerraum_vereinheitlichen(&ohne)
}

pub fn norm_hash(text: &str, sicher: bool) -> String {
    sha256_hex(normalisiere(text, sicher).as_bytes())
}

/// Verlangt dasselbe bekannte Quellsystem und dieselbe belegte, nicht lokale Quellen-ID.
pub fn gleiche_herkunft(a: &Dokument, b: &Dokument) -> bool {
    let unbekannt = |s: &str| matches!(casefold(strip(s)).as_str(), "" | "unbekannt" | "unknown");
    let (Some(Wert::Text(system)), Some(Wert::Text(quelle))) = (a.h("system"), a.h("quelle_id"))
    else {
        return false;
    };
    let gleiches_system = !unbekannt(system) && b.h("system") == Some(&Wert::Text(system.clone()));
    let gleiche_quelle = !unbekannt(quelle)
        && !casefold(strip(quelle)).starts_with("lokal:")
        && b.h("quelle_id") == Some(&Wert::Text(quelle.clone()));
    gleiches_system && gleiche_quelle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisierung_wie_python() {
        assert_eq!(
            normalisiere("  Ein *Test*\r\n# Zeile \t zwei ", false),
            "ein test zeile zwei"
        );
        assert_eq!(normalisiere("A \r\nB  \r\n\r\n", true), "A\nB");
        assert_eq!(norm_hash("", false), norm_hash(" * ", false));
        assert_ne!(norm_hash(" * ", true), norm_hash("", true));
    }
}

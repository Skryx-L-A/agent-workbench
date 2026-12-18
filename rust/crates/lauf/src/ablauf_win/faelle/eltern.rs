//! Step 6d against the stand-in of the system: a parent of a project root outside the profiles without the entry `(RA,S)` of the
//! capability, which the person may not write, ends the start with 69 `lauf.eltern_ohne_eintrag` and the step of the
//! administrator (Entscheid des Orchestrators, 15.12.2026). Fail closed as before: no helper, no window grant, no starter.

use super::{
    AC_ORDNER, ARBEIT, ARBEIT_PROGRAMM, Attrappe, START, freigaben_ruf, lauf, opencode, os, sockel,
};
use crate::ablauf_win::uebergabe::Ende;
use crate::fehler::{Fehler, Schritt};

/// The parent without the entry: its own word and the second line, before the window grant and before any helper; the
/// service gets exit code and code only; no path in the line.
#[test]
fn ein_elternordner_ohne_eintrag_endet_mit_69_vor_jedem_helfer() {
    let s = Attrappe {
        freigaben: Err(Fehler::ElternOhneEintrag.im_schritt(Schritt::Freigabe)),
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    let zeile = f.zeile();
    assert_eq!(
        (f.exitcode(), zeile.as_str()),
        (
            69,
            "lauf.eltern_ohne_eintrag: Elternordner einer Projektwurzel ohne Eintrag (schritt=6d.freigabe)\n\
             lauf.eltern_hinweis: Admin: wb laufordner anlegen erneut\n"
        )
    );
    assert_eq!(s.sitzung(), [freigaben_ruf(ARBEIT_PROGRAMM)]);
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some("zeile 69 lauf.eltern_ohne_eintrag\n")
    );
    for pfad in [START, ARBEIT, ARBEIT_PROGRAMM, AC_ORDNER, ":\\", "\\"] {
        assert!(!zeile.contains(pfad), "{pfad} in {zeile:?}");
    }
}

/// Counter probes: with the entry (the grants succeed) the start runs to the starter as before; another refusal of the system
/// keeps the old answer, 69 `lauf.einschluss_fehlt` with `os=5` and no second line, also before any helper.
#[test]
fn mit_eintrag_startet_es_und_ein_anderer_fehler_bleibt_wie_bisher() {
    let gut = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(
        crate::ablauf_win::lauf(&gut, &os(&[START]), ["PATH"]),
        Ende::Agent(0)
    );
    assert!(gut.sitzung().len() > 1, "{:?}", gut.sitzung());
    let s = Attrappe {
        freigaben: Err(Fehler::EinschlussFehlt.mit_ursache(Schritt::Freigabe, Some(5))),
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(
        (f.exitcode(), f.zeile().as_str()),
        (
            69,
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=6d.freigabe, os=5)\n"
        )
    );
    assert_ne!(f, Fehler::ElternOhneEintrag);
    assert_eq!(s.sitzung(), [freigaben_ruf(ARBEIT_PROGRAMM)]);
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some("zeile 69 lauf.einschluss_fehlt\n")
    );
}

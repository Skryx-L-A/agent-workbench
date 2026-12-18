//! `lauf.eltern_ohne_eintrag`: a parent of a project root outside the profiles without the entry of the capability (step 6d
//! under Windows; Entscheid des Orchestrators, 15.12.2026).

use super::{ELTERN_HINWEIS, Fehler, Schritt};

/// The code ends the start with 69, names the step and carries the second line with the step of the administrator; it is
/// neither `lauf.einschluss_fehlt` nor `lauf.programmordner_gesperrt`.
#[test]
fn ein_elternordner_ohne_eintrag_endet_mit_69_und_dem_hinweis() {
    let f = Fehler::ElternOhneEintrag.im_schritt(Schritt::Freigabe);
    assert_eq!(
        (f.exitcode(), f.code(), f.zeile().as_str()),
        (
            69,
            "lauf.eltern_ohne_eintrag",
            "lauf.eltern_ohne_eintrag: Elternordner einer Projektwurzel ohne Eintrag (schritt=6d.freigabe)\n\
             lauf.eltern_hinweis: Admin: wb laufordner anlegen erneut\n"
        )
    );
    assert_eq!(
        Fehler::ElternOhneEintrag.zeile(),
        "lauf.eltern_ohne_eintrag: Elternordner einer Projektwurzel ohne Eintrag\n\
         lauf.eltern_hinweis: Admin: wb laufordner anlegen erneut\n"
    );
    assert_eq!(f.teil_zeile().as_deref(), Some(ELTERN_HINWEIS));
    assert!(f.zeile().is_ascii() && f.zeile().len() <= 200);
    assert_eq!(f, Fehler::ElternOhneEintrag);
    assert_ne!(f, Fehler::EinschlussFehlt);
    assert_ne!(f, Fehler::ProgrammordnerGesperrt);
    // the old answer for every other refusal of the system stays
    let alt = Fehler::EinschlussFehlt.mit_ursache(Schritt::Freigabe, Some(5));
    assert_eq!(
        (alt.exitcode(), alt.zeile().as_str()),
        (
            69,
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=6d.freigabe, os=5)\n"
        )
    );
    assert_eq!(alt.teil_zeile(), None);
}

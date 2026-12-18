//! Contract 3.2 and case 10: each transition is accepted from each of its states and refused with
//! `falscher_stand` from every other state. The actor is always one the rights allow.

use crate::{Akteur, Code, Handlung, Stand, Urteil};

use super::hilfe::{
    abgelehnt, abnehmen, agent, annehmen, braucht_dich, ergebnis, fortsetzen, im_stand, mensch,
    parken_bis, pruefnotiz, pruefung, uebernehmen, umadressieren, unterbrechen, verwerfen,
    wieder_oeffnen, zurueckgeben,
};

struct Fall {
    name: &'static str,
    akteur: Akteur,
    handlung: fn() -> Handlung,
    erlaubt: &'static [Stand],
}

fn fall(
    name: &'static str,
    akteur: Akteur,
    handlung: fn() -> Handlung,
    erlaubt: &'static [Stand],
) -> Fall {
    Fall {
        name,
        akteur,
        handlung,
        erlaubt,
    }
}

fn faelle_arbeit() -> Vec<Fall> {
    vec![
        fall(
            "Annehmen",
            mensch(),
            || annehmen("t1", &["bob"]),
            &[Stand::Triage],
        ),
        // From `laeuft` the same agent again is the idempotent repeat, not a new transition.
        fall(
            "Uebernehmen",
            agent("ada"),
            || uebernehmen("t1"),
            &[Stand::Offen, Stand::Zurueckgegeben, Stand::Laeuft],
        ),
        // From `zur_abnahme` the same result again is the idempotent repeat.
        fall(
            "Ergebnis",
            agent("ada"),
            || ergebnis("t1"),
            &[Stand::Laeuft, Stand::ZurAbnahme],
        ),
        fall(
            "Parken",
            agent("ada"),
            || parken_bis("t1", 50),
            &[Stand::Laeuft],
        ),
        fall(
            "BrauchtDich",
            mensch(),
            || braucht_dich("t1"),
            &[Stand::Laeuft, Stand::Wartet],
        ),
        fall(
            "PruefungAnfordern",
            mensch(),
            || pruefung("t1", "bob"),
            &[Stand::ZurAbnahme],
        ),
        fall(
            "Pruefnotiz",
            agent("bob"),
            || pruefnotiz("t1", Urteil::Bestanden),
            &[Stand::InPruefung],
        ),
    ]
}

fn faelle_fuehrung() -> Vec<Fall> {
    vec![
        fall(
            "Abnehmen",
            mensch(),
            || abnehmen("t1"),
            &[Stand::ZurAbnahme],
        ),
        fall(
            "Zurueckgeben",
            mensch(),
            || zurueckgeben("t1"),
            &[Stand::ZurAbnahme],
        ),
        fall(
            "WiederOeffnen",
            mensch(),
            || wieder_oeffnen("t1"),
            &[Stand::Abgenommen],
        ),
        fall(
            "Verwerfen",
            mensch(),
            || verwerfen("t1"),
            &[
                Stand::Triage,
                Stand::Offen,
                Stand::Laeuft,
                Stand::Wartet,
                Stand::BrauchtDich,
                Stand::ZurAbnahme,
                Stand::InPruefung,
                Stand::Zurueckgegeben,
                Stand::Unterbrochen,
            ],
        ),
        fall(
            "Umadressieren",
            mensch(),
            || umadressieren("t1", &["bob"]),
            &[
                Stand::Offen,
                Stand::Zurueckgegeben,
                Stand::Laeuft,
                Stand::Wartet,
                Stand::BrauchtDich,
                Stand::Unterbrochen,
            ],
        ),
        fall(
            "Unterbrechen",
            Akteur::System,
            || unterbrechen("t1"),
            &[Stand::Laeuft, Stand::ZurAbnahme, Stand::InPruefung],
        ),
        fall(
            "Fortsetzen",
            mensch(),
            || fortsetzen("t1"),
            &[Stand::Unterbrochen],
        ),
    ]
}

fn pruefe(faelle: &[Fall]) {
    for f in faelle {
        for s in Stand::ALLE {
            let mut w = im_stand(s);
            if f.erlaubt.contains(&s) {
                let antwort = w.anwenden(&f.akteur, (f.handlung)(), None);
                assert!(
                    antwort.is_ok(),
                    "{} aus {}: {antwort:?}",
                    f.name,
                    s.als_text()
                );
            } else {
                let code = abgelehnt(&mut w, &f.akteur, (f.handlung)());
                assert_eq!(code, Code::FalscherStand, "{} aus {}", f.name, s.als_text());
            }
        }
    }
}

#[test]
fn arbeitsschritte_nur_aus_ihren_staenden() {
    pruefe(&faelle_arbeit());
}

#[test]
fn fuehrungsschritte_nur_aus_ihren_staenden() {
    pruefe(&faelle_fuehrung());
}

#[test]
fn verworfen_bleibt_verworfen() {
    let mut w = im_stand(Stand::Verworfen);
    for h in [
        uebernehmen("t1"),
        abnehmen("t1"),
        fortsetzen("t1"),
        wieder_oeffnen("t1"),
    ] {
        let a = if matches!(h, Handlung::Uebernehmen { .. }) {
            agent("ada")
        } else {
            mensch()
        };
        assert_eq!(abgelehnt(&mut w, &a, h), Code::FalscherStand);
    }
}

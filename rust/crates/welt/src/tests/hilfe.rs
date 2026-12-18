//! Builders shared by the tests.

use std::collections::BTreeSet;

use crate::{
    AbnahmeGrund, Akteur, Art, Code, Handlung, Neu, Stand, Stufe, Urteil, Weckbedingung, Welt,
    Wirkung, Ziel,
};

/// The identifier of the human in every test world.
pub(super) const MENSCH: &str = "lena";

pub(super) fn mensch() -> Akteur {
    Akteur::Mensch(MENSCH.to_owned())
}

pub(super) fn agent(kennung: &str) -> Akteur {
    Akteur::Agent(kennung.to_owned())
}

pub(super) fn namen(liste: &[&str]) -> Vec<String> {
    liste.iter().map(|k| (*k).to_owned()).collect()
}

/// Main agent `haupt`, leader `leiter` of team `t1`, members `ada` and `bob` in `t1`, `cleo` without a team, and
/// the open question `f0` asked by `ada`.
pub(super) fn welt() -> Welt {
    let mut w = Welt::neu("w1", "Testwelt", MENSCH, "haupt").expect("world is created");
    let agenten = [
        ("leiter", Stufe::Teamleiter, Some("t1")),
        ("ada", Stufe::Mitglied, Some("t1")),
        ("bob", Stufe::Mitglied, Some("t1")),
        ("cleo", Stufe::Mitglied, None),
    ];
    for (kennung, stufe, team) in agenten {
        let handlung = Handlung::AgentAnlegen {
            kennung: kennung.to_owned(),
            stufe,
            team: team.map(str::to_owned),
        };
        tun(&mut w, &mensch(), handlung);
    }
    let frage = Handlung::FrageStellen {
        kennung: "f0".to_owned(),
        text: "Welche Farbe?".to_owned(),
    };
    tun(&mut w, &agent("ada"), frage);
    w
}

pub(super) fn tun(w: &mut Welt, a: &Akteur, h: Handlung) -> Vec<Wirkung> {
    w.anwenden(a, h, None).expect("action is accepted")
}

/// Applies a refused action, checks that the world stays the same and returns the code.
pub(super) fn abgelehnt(w: &mut Welt, a: &Akteur, h: Handlung) -> Code {
    let vorher = w.clone();
    let code = w.anwenden(a, h, None).expect_err("action is refused").code;
    assert_eq!(*w, vorher, "a refused action changes nothing");
    code
}

pub(super) fn stand(w: &Welt, kennung: &str) -> Stand {
    w.ticket(kennung).expect("ticket exists").stand
}

pub(super) fn neu_mit(kennung: &str, an: &[&str], art: Art, eltern: Option<&str>) -> Handlung {
    Handlung::Anlegen(Box::new(Neu {
        kennung: kennung.to_owned(),
        titel: format!("Titel {kennung}"),
        ziel: "Ziel".to_owned(),
        art,
        adressaten: namen(an),
        team: None,
        eltern: eltern.map(str::to_owned),
        abhaengigkeiten: Vec::new(),
        risiko: BTreeSet::new(),
    }))
}

pub(super) fn neu(kennung: &str, an: &[&str]) -> Handlung {
    neu_mit(kennung, an, Art::Auftrag, None)
}

/// A ticket for the team `t1`.
pub(super) fn neu_team(kennung: &str) -> Handlung {
    let Handlung::Anlegen(mut felder) = neu(kennung, &[]) else {
        unreachable!("neu builds an Anlegen");
    };
    felder.team = Some("t1".to_owned());
    Handlung::Anlegen(felder)
}

pub(super) fn uebernehmen(ticket: &str) -> Handlung {
    Handlung::Uebernehmen {
        ticket: ticket.to_owned(),
    }
}

pub(super) fn ergebnis(ticket: &str) -> Handlung {
    Handlung::Ergebnis {
        ticket: ticket.to_owned(),
        text: "fertig".to_owned(),
        commit: None,
    }
}

pub(super) fn abnehmen_mit(ticket: &str, grund: AbnahmeGrund, bemerkung: Option<&str>) -> Handlung {
    Handlung::Abnehmen {
        ticket: ticket.to_owned(),
        grund,
        bemerkung: bemerkung.map(str::to_owned),
        dod_bestaetigt: false,
    }
}

pub(super) fn abnehmen(ticket: &str) -> Handlung {
    abnehmen_mit(ticket, AbnahmeGrund::Erledigt, None)
}

pub(super) fn zurueckgeben(ticket: &str) -> Handlung {
    Handlung::Zurueckgeben {
        ticket: ticket.to_owned(),
        bemerkung: "Bitte nachbessern".to_owned(),
    }
}

pub(super) fn wieder_oeffnen(ticket: &str) -> Handlung {
    Handlung::WiederOeffnen {
        ticket: ticket.to_owned(),
        bemerkung: "Fehler gefunden".to_owned(),
    }
}

pub(super) fn verwerfen(ticket: &str) -> Handlung {
    Handlung::Verwerfen {
        ticket: ticket.to_owned(),
        grund: "nicht mehr noetig".to_owned(),
    }
}

pub(super) fn pruefung(ticket: &str, pruefer: &str) -> Handlung {
    Handlung::PruefungAnfordern {
        ticket: ticket.to_owned(),
        pruefer: pruefer.to_owned(),
    }
}

pub(super) fn pruefnotiz(ticket: &str, urteil: Urteil) -> Handlung {
    Handlung::Pruefnotiz {
        ticket: ticket.to_owned(),
        urteil,
        notiz: "geprueft".to_owned(),
    }
}

pub(super) fn parken_bis(ticket: &str, zeit: u64) -> Handlung {
    Handlung::Parken {
        ticket: ticket.to_owned(),
        grund: "wartet auf Termin".to_owned(),
        bedingung: Weckbedingung::Zeit(zeit),
    }
}

pub(super) fn parken_auf(ticket: &str, warteticket: &str) -> Handlung {
    Handlung::Parken {
        ticket: ticket.to_owned(),
        grund: "wartet auf anderes Ticket".to_owned(),
        bedingung: Weckbedingung::Ticket(warteticket.to_owned()),
    }
}

pub(super) fn braucht_dich(ticket: &str) -> Handlung {
    Handlung::BrauchtDich {
        ticket: ticket.to_owned(),
        frage: "f0".to_owned(),
    }
}

pub(super) fn unterbrechen(ticket: &str) -> Handlung {
    Handlung::Unterbrechen {
        ticket: ticket.to_owned(),
    }
}

pub(super) fn fortsetzen(ticket: &str) -> Handlung {
    Handlung::Fortsetzen {
        ticket: ticket.to_owned(),
    }
}

pub(super) fn umadressieren(ticket: &str, an: &[&str]) -> Handlung {
    Handlung::Umadressieren {
        ticket: ticket.to_owned(),
        adressaten: namen(an),
        team: None,
    }
}

pub(super) fn annehmen(ticket: &str, an: &[&str]) -> Handlung {
    Handlung::Annehmen {
        ticket: ticket.to_owned(),
        adressaten: namen(an),
        team: None,
    }
}

pub(super) fn kanal(an: &[&str], text: &str) -> Handlung {
    Handlung::Senden {
        ziel: Ziel::Kanal(namen(an)),
        text: text.to_owned(),
    }
}

/// The agents the effects deliver `ticket` to, in order.
pub(super) fn zugestellt(aus: &[Wirkung], ticket: &str) -> Vec<String> {
    aus.iter()
        .filter_map(|w| match w {
            Wirkung::Zustellen {
                empfaenger,
                ticket: t,
                ..
            } if t == ticket => Some(empfaenger.clone()),
            _ => None,
        })
        .collect()
}

/// A world with ticket `t1` for `ada`, brought into `ziel` by allowed steps only.
pub(super) fn im_stand(ziel: Stand) -> Welt {
    let mut w = welt();
    if ziel == Stand::Triage {
        tun(&mut w, &mensch(), neu("t1", &[]));
        return w;
    }
    tun(&mut w, &mensch(), neu("t1", &["ada"]));
    if ziel == Stand::Verworfen {
        tun(&mut w, &mensch(), verwerfen("t1"));
    } else if ziel != Stand::Offen {
        tun(&mut w, &agent("ada"), uebernehmen("t1"));
        nach_laeuft(&mut w, ziel);
    }
    assert_eq!(stand(&w, "t1"), ziel, "built state");
    w
}

fn nach_laeuft(w: &mut Welt, ziel: Stand) {
    match ziel {
        Stand::Wartet => {
            tun(w, &agent("ada"), parken_bis("t1", 100));
        }
        Stand::BrauchtDich => {
            tun(w, &agent("haupt"), braucht_dich("t1"));
        }
        Stand::Unterbrochen => {
            tun(w, &Akteur::System, unterbrechen("t1"));
        }
        Stand::ZurAbnahme | Stand::InPruefung | Stand::Abgenommen | Stand::Zurueckgegeben => {
            tun(w, &agent("ada"), ergebnis("t1"));
            let schritt = match ziel {
                Stand::InPruefung => Some(pruefung("t1", "bob")),
                Stand::Abgenommen => Some(abnehmen("t1")),
                Stand::Zurueckgegeben => Some(zurueckgeben("t1")),
                _ => None,
            };
            if let Some(h) = schritt {
                tun(w, &mensch(), h);
            }
        }
        Stand::Triage | Stand::Offen | Stand::Laeuft | Stand::Verworfen => {}
    }
}

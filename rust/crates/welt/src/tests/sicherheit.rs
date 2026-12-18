//! One case per security rule of contract section 4.5. Each case passes only while its rule holds; without the
//! rule the refused action would be accepted.

use std::collections::BTreeSet;

use crate::{
    AbnahmeRolle, AgentZustand, Akteur, Code, Handlung, Neu, Risiko, RisikoAbnahme, Stand, Stufe,
    Urteil, WeltZustand,
};

use super::hilfe::{
    MENSCH, abgelehnt, abnehmen, agent, ergebnis, im_stand, kanal, mensch, neu, neu_team,
    parken_bis, pruefnotiz, pruefung, stand, tun, uebernehmen, verwerfen, welt, wieder_oeffnen,
    zugestellt, zurueckgeben,
};

fn admin() -> Akteur {
    Akteur::Admin("betrieb".to_owned())
}

/// Ticket `t1` from `von` for `an`, with the risk `schnittstelle`, taken by `an` and with a result.
fn risikoticket(von: &Akteur, an: &str) -> crate::Welt {
    let mut w = welt();
    let Handlung::Anlegen(mut felder) = neu("t1", &[an]) else {
        unreachable!("neu builds an Anlegen");
    };
    felder.risiko = BTreeSet::from([Risiko::Schnittstelle]);
    tun(&mut w, von, Handlung::Anlegen(felder));
    tun(&mut w, &agent(an), uebernehmen("t1"));
    tun(&mut w, &agent(an), ergebnis("t1"));
    w
}

/// R-WELT-ROLLE
#[test]
fn unbekannter_agent_wird_abgelehnt() {
    let mut w = welt();
    assert_eq!(
        abgelehnt(&mut w, &agent("eve"), neu("t1", &["ada"])),
        Code::UnbekannterAkteur
    );
    let falscher_mensch = Akteur::Mensch("eve".to_owned());
    assert_eq!(
        abgelehnt(&mut w, &falscher_mensch, neu("t1", &["ada"])),
        Code::UnbekannterAkteur
    );
    // A name of the human or a reserved name is never an agent.
    for name in [MENSCH, "system", "admin"] {
        let h = Handlung::AgentAnlegen {
            kennung: name.to_owned(),
            stufe: Stufe::Mitglied,
            team: None,
        };
        assert_eq!(abgelehnt(&mut w, &mensch(), h), Code::KennungUngueltig);
    }
    let zweiter = Handlung::AgentAnlegen {
        kennung: "chef".to_owned(),
        stufe: Stufe::Hauptagent,
        team: None,
    };
    assert_eq!(abgelehnt(&mut w, &mensch(), zweiter), Code::NichtBerechtigt);
    let durch_mitglied = Handlung::AgentAnlegen {
        kennung: "neu1".to_owned(),
        stufe: Stufe::Mitglied,
        team: None,
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("ada"), durch_mitglied),
        Code::NichtBerechtigt
    );
}

/// R-WELT-UEBERNAHME
#[test]
fn zweites_laufendes_ticket_wird_abgelehnt() {
    let mut w = im_stand(Stand::Laeuft);
    tun(&mut w, &mensch(), neu("t2", &["ada", "bob"]));
    assert_eq!(
        abgelehnt(&mut w, &agent("ada"), uebernehmen("t2")),
        Code::Besetzt
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), uebernehmen("t1")),
        Code::FalscherStand
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("cleo"), uebernehmen("t2")),
        Code::NichtAdressiert
    );
    assert_eq!(
        abgelehnt(&mut w, &mensch(), uebernehmen("t2")),
        Code::NichtBerechtigt
    );
    let pause = Handlung::AgentZustand {
        agent: "bob".to_owned(),
        zustand: AgentZustand::Pausiert,
    };
    tun(&mut w, &mensch(), pause);
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), uebernehmen("t2")),
        Code::AgentNichtAktiv
    );
}

/// R-WELT-NUR-BEARBEITER
#[test]
fn fremdes_ergebnis_wird_abgelehnt() {
    let mut w = im_stand(Stand::Laeuft);
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), ergebnis("t1")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), ergebnis("t1")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &mensch(), ergebnis("t1")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), parken_bis("t1", 5)),
        Code::NichtBerechtigt
    );
}

/// R-WELT-PRUEFER-FREMD
#[test]
fn bearbeiter_als_pruefer_wird_abgelehnt() {
    let mut w = im_stand(Stand::ZurAbnahme);
    assert_eq!(
        abgelehnt(&mut w, &mensch(), pruefung("t1", "ada")),
        Code::PrueferBefangen
    );
    // With a risk, neither the sender nor the requester reviews.
    let mut w = risikoticket(&agent("bob"), "ada");
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), pruefung("t1", "bob")),
        Code::PrueferBefangen
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), pruefung("t1", "haupt")),
        Code::PrueferBefangen
    );
    tun(&mut w, &agent("haupt"), pruefung("t1", "cleo"));
    // Without a risk, the sender may review.
    let mut w = welt();
    tun(&mut w, &agent("bob"), neu("t1", &["ada"]));
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
    tun(&mut w, &agent("ada"), ergebnis("t1"));
    tun(&mut w, &agent("haupt"), pruefung("t1", "bob"));
}

/// R-WELT-ABNAHME
#[test]
fn bearbeiter_nimmt_nicht_ab() {
    let mut w = welt();
    tun(&mut w, &mensch(), neu_team("t1"));
    tun(&mut w, &agent("leiter"), uebernehmen("t1"));
    tun(&mut w, &agent("leiter"), ergebnis("t1"));
    assert_eq!(
        abgelehnt(&mut w, &agent("leiter"), abnehmen("t1")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("leiter"), zurueckgeben("t1")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), abnehmen("t1")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &admin(), abnehmen("t1")),
        Code::NichtBerechtigt
    );
    tun(&mut w, &agent("haupt"), abnehmen("t1"));
    // A leader approves only tickets of its team.
    let mut w = im_stand(Stand::ZurAbnahme);
    assert_eq!(
        abgelehnt(&mut w, &agent("leiter"), abnehmen("t1")),
        Code::NichtBerechtigt
    );
}

/// R-WELT-RISIKO
#[test]
fn risiko_ohne_urteil_nur_mensch() {
    let mut w = risikoticket(&mensch(), "ada");
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), abnehmen("t1")),
        Code::RisikoNurMensch
    );
    tun(&mut w, &agent("haupt"), pruefung("t1", "bob"));
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), abnehmen("t1")),
        Code::FalscherStand
    );
    tun(&mut w, &agent("bob"), pruefnotiz("t1", Urteil::Bestanden));
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), abnehmen("t1")),
        Code::RisikoNurMensch
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("cleo"), abnehmen("t1")),
        Code::RisikoNurMensch
    );
    let mut streng = w.clone();
    tun(&mut w, &agent("bob"), abnehmen("t1"));
    let rolle = w
        .ticket("t1")
        .and_then(|t| t.abnahme.as_ref())
        .map(|a| a.rolle);
    assert_eq!(rolle, Some(AbnahmeRolle::Pruefer));
    // With the setting `mensch`, the reviewer does not approve either.
    let nur_mensch = Handlung::RisikoAbnahmeSetzen {
        wert: RisikoAbnahme::Mensch,
    };
    tun(&mut streng, &admin(), nur_mensch);
    assert_eq!(
        abgelehnt(&mut streng, &agent("bob"), abnehmen("t1")),
        Code::RisikoNurMensch
    );
    tun(&mut streng, &mensch(), abnehmen("t1"));
    assert_eq!(stand(&streng, "t1"), Stand::Abgenommen);
}

/// R-WELT-RISIKO-SENKEN
#[test]
fn hauptagent_senkt_risiko_nicht() {
    let mut w = risikoticket(&mensch(), "ada");
    let senken = Handlung::RisikoSetzen {
        ticket: "t1".to_owned(),
        risiko: BTreeSet::new(),
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), senken.clone()),
        Code::NichtBerechtigt
    );
    let tauschen = Handlung::RisikoSetzen {
        ticket: "t1".to_owned(),
        risiko: BTreeSet::from([Risiko::Datenaufbau]),
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), tauschen),
        Code::NichtBerechtigt
    );
    let heben = Handlung::RisikoSetzen {
        ticket: "t1".to_owned(),
        risiko: BTreeSet::from([Risiko::Schnittstelle, Risiko::Datenaufbau]),
    };
    tun(&mut w, &agent("haupt"), heben);
    tun(&mut w, &mensch(), senken);
    assert!(w.ticket("t1").is_some_and(|t| t.risiko.is_empty()));
}

/// R-WELT-RUECKGABE
#[test]
fn rueckgabe_nur_an_bearbeiter() {
    let mut w = welt();
    tun(&mut w, &mensch(), neu_team("t1"));
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
    tun(&mut w, &agent("ada"), ergebnis("t1"));
    let aus = tun(&mut w, &agent("haupt"), zurueckgeben("t1"));
    assert_eq!(zugestellt(&aus, "t1"), ["ada"]);
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), uebernehmen("t1")),
        Code::NichtAdressiert
    );
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
}

/// R-WELT-WIEDEROEFFNEN
#[test]
fn mensch_abnahme_oeffnet_nur_mensch() {
    let mut w = im_stand(Stand::Abgenommen);
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), wieder_oeffnen("t1")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("ada"), wieder_oeffnen("t1")),
        Code::NichtBerechtigt
    );
    let aus = tun(&mut w, &mensch(), wieder_oeffnen("t1"));
    assert_eq!(zugestellt(&aus, "t1"), ["ada"]);
    assert_eq!(stand(&w, "t1"), Stand::Zurueckgegeben);
}

/// R-WELT-ENDSTAND
#[test]
fn abgenommen_wird_nicht_verworfen() {
    let mut w = im_stand(Stand::Abgenommen);
    assert_eq!(
        abgelehnt(&mut w, &mensch(), verwerfen("t1")),
        Code::FalscherStand
    );
    let mut w = im_stand(Stand::Verworfen);
    assert_eq!(
        abgelehnt(&mut w, &mensch(), verwerfen("t1")),
        Code::FalscherStand
    );
    // Only the sender, the main agent and the human discard.
    let mut w = im_stand(Stand::Offen);
    assert_eq!(
        abgelehnt(&mut w, &agent("ada"), verwerfen("t1")),
        Code::NichtBerechtigt
    );
    tun(&mut w, &agent("haupt"), verwerfen("t1"));
}

/// R-WELT-ANTWORT
#[test]
fn agent_beantwortet_keine_frage() {
    let mut w = welt();
    let antwort = Handlung::FrageBeantworten {
        frage: "f0".to_owned(),
        antwort: "Rot".to_owned(),
    };
    for a in ["ada", "haupt"] {
        assert_eq!(
            abgelehnt(&mut w, &agent(a), antwort.clone()),
            Code::NichtBerechtigt
        );
    }
    assert_eq!(
        abgelehnt(&mut w, &Akteur::System, kanal(&["ada"], "x")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &admin(), kanal(&["ada"], "x")),
        Code::NichtBerechtigt
    );
    tun(&mut w, &agent("bob"), kanal(&["ada"], "von bob"));
    assert_eq!(w.kanal().last().map(|n| n.von.clone()), Some(agent("bob")));
    tun(&mut w, &mensch(), antwort);
}

/// R-WELT-EINSTELLUNG
#[test]
fn hauptagent_setzt_keine_einstellung() {
    let mut w = welt();
    let streng = Handlung::RisikoAbnahmeSetzen {
        wert: RisikoAbnahme::Mensch,
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), streng.clone()),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &mensch(), streng.clone()),
        Code::NichtBerechtigt
    );
    tun(&mut w, &admin(), streng);
    assert_eq!(w.risiko_abnahme(), RisikoAbnahme::Mensch);
    // The admin does nothing else.
    assert_eq!(
        abgelehnt(&mut w, &admin(), neu("t1", &["ada"])),
        Code::NichtBerechtigt
    );
}

/// R-WELT-SYSTEM
#[test]
fn system_nimmt_nicht_ab() {
    let mut w = im_stand(Stand::ZurAbnahme);
    assert_eq!(
        abgelehnt(&mut w, &Akteur::System, abnehmen("t1")),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &Akteur::System, neu("t2", &["bob"])),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &mensch(), Handlung::Wecken { jetzt: 1 }),
        Code::NichtBerechtigt
    );
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), Handlung::Wecken { jetzt: 1 }),
        Code::NichtBerechtigt
    );
}

/// R-WELT-STILLSTAND
#[test]
fn pausierte_welt_sperrt_uebernahme() {
    let mut w = welt();
    tun(&mut w, &mensch(), neu("t1", &["ada"]));
    let pause = Handlung::WeltZustand {
        zustand: WeltZustand::Pausiert,
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), pause.clone()),
        Code::NichtBerechtigt
    );
    tun(&mut w, &mensch(), pause);
    assert_eq!(
        abgelehnt(&mut w, &agent("ada"), uebernehmen("t1")),
        Code::WeltSteht
    );
    let weiter = Handlung::WeltZustand {
        zustand: WeltZustand::Laeuft,
    };
    tun(&mut w, &mensch(), weiter);
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
}

#[test]
fn agent_setzt_den_eigenen_zustand_nicht() {
    let mut w = welt();
    let selbst = Handlung::AgentZustand {
        agent: "haupt".to_owned(),
        zustand: AgentZustand::Archiviert,
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), selbst),
        Code::NichtBerechtigt
    );
    let fremd = Handlung::AgentZustand {
        agent: "ada".to_owned(),
        zustand: AgentZustand::Pausiert,
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("leiter"), fremd),
        Code::NichtBerechtigt
    );
}

#[test]
fn texte_haben_grenzen() {
    let mut w = welt();
    let lang = Handlung::Anlegen(Box::new(Neu {
        kennung: "t1".to_owned(),
        titel: "x".repeat(crate::TITEL_MAX + 1),
        ziel: String::new(),
        art: crate::Art::Auftrag,
        adressaten: vec!["ada".to_owned()],
        team: None,
        eltern: None,
        abhaengigkeiten: Vec::new(),
        risiko: BTreeSet::new(),
    }));
    assert_eq!(abgelehnt(&mut w, &mensch(), lang), Code::ZuLang);
    assert_eq!(
        abgelehnt(&mut w, &mensch(), neu("../t1", &["ada"])),
        Code::KennungUngueltig
    );
    tun(&mut w, &mensch(), neu("t1", &["ada"]));
    assert_eq!(
        abgelehnt(&mut w, &mensch(), neu("t1", &["ada"])),
        Code::KennungBelegt
    );
    assert!(!crate::kennung_gueltig(&"a".repeat(crate::KENNUNG_MAX + 1)));
    assert!(crate::kennung_gueltig(&"a".repeat(crate::KENNUNG_MAX)));
}

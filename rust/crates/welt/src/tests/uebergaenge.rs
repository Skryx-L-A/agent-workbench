//! The allowed transitions of contract 3.2 with their effects, and the rules that stay (3.3).

use std::collections::BTreeSet;

use crate::{
    AbnahmeGrund, AbnahmeRolle, AgentZustand, Akteur, Anlass, Art, Code, Handlung, Risiko, Stand,
    Urteil, WeltZustand, Wirkung, Ziel,
};

use super::hilfe::{
    MENSCH, abgelehnt, abnehmen, abnehmen_mit, agent, annehmen, ergebnis, fortsetzen, im_stand,
    kanal, mensch, neu, neu_mit, neu_team, parken_auf, pruefnotiz, pruefung, stand, tun,
    uebernehmen, umadressieren, unterbrechen, verwerfen, welt, wieder_oeffnen, zugestellt,
};

#[test]
fn zug_legt_sein_ergebnis_zur_abnahme_ab() {
    let mut w = welt();
    let aus = tun(&mut w, &mensch(), neu("t1", &["ada"]));
    assert_eq!(zugestellt(&aus, "t1"), ["ada"]);
    assert_eq!(stand(&w, "t1"), Stand::Offen);
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
    assert_eq!(stand(&w, "t1"), Stand::Laeuft);
    let aus = tun(&mut w, &agent("ada"), ergebnis("t1"));
    assert_eq!(stand(&w, "t1"), Stand::ZurAbnahme);
    assert!(aus.contains(&Wirkung::Ergebnis {
        empfaenger: mensch(),
        ticket: "t1".to_owned(),
        fassung: 1,
    }));
    tun(&mut w, &mensch(), abnehmen("t1"));
    let t = w.ticket("t1").expect("ticket");
    assert_eq!(t.stand, Stand::Abgenommen);
    assert_eq!(
        t.abnahme.as_ref().map(|a| a.rolle),
        Some(AbnahmeRolle::Mensch)
    );
}

#[test]
fn triage_geht_an_den_hauptagenten() {
    let mut w = welt();
    let aus = tun(&mut w, &agent("cleo"), neu("t1", &[]));
    assert_eq!(stand(&w, "t1"), Stand::Triage);
    assert_eq!(zugestellt(&aus, "t1"), ["haupt"]);
    let aus = tun(&mut w, &agent("haupt"), annehmen("t1", &["bob"]));
    assert_eq!(stand(&w, "t1"), Stand::Offen);
    assert_eq!(zugestellt(&aus, "t1"), ["bob"]);
}

#[test]
fn teamticket_geht_an_das_ganze_team() {
    let mut w = welt();
    let aus = tun(&mut w, &mensch(), neu_team("t1"));
    assert_eq!(zugestellt(&aus, "t1"), ["ada", "bob", "leiter"]);
    tun(&mut w, &agent("bob"), uebernehmen("t1"));
    tun(&mut w, &agent("bob"), ergebnis("t1"));
    tun(&mut w, &agent("leiter"), abnehmen("t1"));
    let rolle = w
        .ticket("t1")
        .and_then(|t| t.abnahme.as_ref())
        .map(|a| a.rolle);
    assert_eq!(rolle, Some(AbnahmeRolle::Fuehrung));
}

#[test]
fn pruefung_meldet_das_urteil_dem_anfordernden() {
    let mut w = im_stand(Stand::ZurAbnahme);
    let aus = tun(&mut w, &agent("haupt"), pruefung("t1", "bob"));
    assert_eq!(zugestellt(&aus, "t1"), ["bob"]);
    assert_eq!(stand(&w, "t1"), Stand::InPruefung);
    let aus = tun(&mut w, &agent("bob"), pruefnotiz("t1", Urteil::Maengel));
    assert_eq!(zugestellt(&aus, "t1"), ["haupt"]);
    assert_eq!(stand(&w, "t1"), Stand::ZurAbnahme);
    // The same version is not reviewed twice.
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), pruefung("t1", "cleo")),
        Code::FalscherStand
    );
    // Defects: the approval needs a remark (contract 3.3.6).
    assert_eq!(
        abgelehnt(&mut w, &agent("haupt"), abnehmen("t1")),
        Code::BemerkungFehlt
    );
    tun(
        &mut w,
        &agent("haupt"),
        abnehmen_mit("t1", AbnahmeGrund::Erledigt, Some("Maengel sind klein")),
    );
    assert_eq!(stand(&w, "t1"), Stand::Abgenommen);
}

#[test]
fn teilweise_legt_einen_rest_an() {
    let mut w = im_stand(Stand::ZurAbnahme);
    assert_eq!(
        abgelehnt(
            &mut w,
            &mensch(),
            abnehmen_mit("t1", AbnahmeGrund::Teilweise, None)
        ),
        Code::BemerkungFehlt
    );
    let aus = tun(
        &mut w,
        &mensch(),
        abnehmen_mit("t1", AbnahmeGrund::Teilweise, Some("Tests fehlen")),
    );
    assert_eq!(zugestellt(&aus, "t1-rest"), ["ada"]);
    let rest = w.ticket("t1-rest").expect("rest");
    assert_eq!(rest.stand, Stand::Offen);
    assert_eq!(rest.herkunft.as_deref(), Some("t1"));
    assert!(rest.ziel.contains("Tests fehlen"));
}

#[test]
fn letztes_kind_hebt_das_eltern() {
    let mut w = welt();
    tun(
        &mut w,
        &mensch(),
        neu_mit("v1", &["haupt"], Art::Vorhaben, None),
    );
    tun(
        &mut w,
        &mensch(),
        neu_mit("s1", &["ada"], Art::Story, Some("v1")),
    );
    tun(
        &mut w,
        &mensch(),
        neu_mit("s2", &["bob"], Art::Story, Some("v1")),
    );
    tun(
        &mut w,
        &mensch(),
        neu_mit("s3", &["cleo"], Art::Story, Some("v1")),
    );
    assert_eq!(
        abgelehnt(
            &mut w,
            &mensch(),
            neu_mit("x1", &["ada"], Art::Task, Some("v1"))
        ),
        Code::ElternUngueltig
    );
    tun(&mut w, &mensch(), verwerfen("s3"));
    for (kind, bearbeiter) in [("s1", "ada"), ("s2", "bob")] {
        tun(&mut w, &agent(bearbeiter), uebernehmen(kind));
        tun(&mut w, &agent(bearbeiter), ergebnis(kind));
        assert_eq!(
            stand(&w, "v1"),
            Stand::Offen,
            "parent waits for its children"
        );
        let aus = tun(&mut w, &mensch(), abnehmen(kind));
        if kind == "s2" {
            assert_eq!(zugestellt(&aus, "v1"), ["haupt"]);
        }
    }
    let eltern = w.ticket("v1").expect("parent");
    assert_eq!(eltern.stand, Stand::ZurAbnahme);
    assert_eq!(
        eltern.ergebnis.as_ref().map(|e| e.verfasser.clone()),
        Some(Akteur::System)
    );
    // A parent with only discarded children does not move.
    tun(
        &mut w,
        &mensch(),
        neu_mit("v2", &["haupt"], Art::Vorhaben, None),
    );
    tun(
        &mut w,
        &mensch(),
        neu_mit("s4", &["ada"], Art::Story, Some("v2")),
    );
    tun(&mut w, &mensch(), verwerfen("s4"));
    assert_eq!(stand(&w, "v2"), Stand::Offen);
}

#[test]
fn wecken_nach_zeit_geht_an_den_bearbeiter() {
    let mut w = im_stand(Stand::Wartet);
    assert_eq!(w.naechste_weckzeit(), Some(100));
    let aus = tun(&mut w, &Akteur::System, Handlung::Wecken { jetzt: 99 });
    assert_eq!(aus, Vec::<Wirkung>::new());
    assert_eq!(stand(&w, "t1"), Stand::Wartet);
    let aus = tun(&mut w, &Akteur::System, Handlung::Wecken { jetzt: 100 });
    assert_eq!(zugestellt(&aus, "t1"), ["ada"]);
    assert_eq!(stand(&w, "t1"), Stand::Offen);
    assert_eq!(w.naechste_weckzeit(), None);
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
}

#[test]
fn warteticket_weckt_bei_abnahme() {
    let mut w = welt();
    tun(&mut w, &mensch(), neu("t1", &["bob"]));
    tun(&mut w, &mensch(), neu("t2", &["ada"]));
    tun(&mut w, &agent("bob"), uebernehmen("t1"));
    tun(&mut w, &agent("ada"), uebernehmen("t2"));
    tun(&mut w, &agent("ada"), parken_auf("t2", "t1"));
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), parken_auf("t1", "t2")),
        Code::Zyklus
    );
    tun(&mut w, &agent("bob"), ergebnis("t1"));
    let aus = tun(&mut w, &mensch(), abnehmen("t1"));
    assert_eq!(zugestellt(&aus, "t2"), ["ada"]);
    assert_eq!(stand(&w, "t2"), Stand::Offen);
}

#[test]
fn antwort_oeffnet_das_ticket() {
    let mut w = im_stand(Stand::BrauchtDich);
    assert_eq!(
        abgelehnt(
            &mut w,
            &agent("haupt"),
            Handlung::FrageBeantworten {
                frage: "f0".to_owned(),
                antwort: "Blau".to_owned(),
            },
        ),
        Code::NichtBerechtigt
    );
    let aus = tun(
        &mut w,
        &mensch(),
        Handlung::FrageBeantworten {
            frage: "f0".to_owned(),
            antwort: "Blau".to_owned(),
        },
    );
    assert!(aus.contains(&Wirkung::Antwort {
        empfaenger: "ada".to_owned(),
        frage: "f0".to_owned(),
    }));
    assert_eq!(zugestellt(&aus, "t1"), ["ada"]);
    assert_eq!(stand(&w, "t1"), Stand::Offen);
}

#[test]
fn zurueckgenommene_frage_oeffnet_das_ticket() {
    let mut w = im_stand(Stand::BrauchtDich);
    let h = Handlung::FrageZuruecknehmen {
        frage: "f0".to_owned(),
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), h.clone()),
        Code::NichtBerechtigt
    );
    tun(&mut w, &agent("ada"), h.clone());
    assert_eq!(stand(&w, "t1"), Stand::Offen);
    assert_eq!(abgelehnt(&mut w, &mensch(), h), Code::FrageNichtOffen);
}

#[test]
fn hauptagent_oeffnet_eine_ki_abnahme_wieder() {
    let mut w = welt();
    tun(&mut w, &mensch(), neu_team("t1"));
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
    tun(&mut w, &agent("ada"), ergebnis("t1"));
    tun(&mut w, &agent("leiter"), abnehmen("t1"));
    assert_eq!(
        abgelehnt(&mut w, &agent("cleo"), wieder_oeffnen("t1")),
        Code::NichtBerechtigt
    );
    let aus = tun(&mut w, &agent("haupt"), wieder_oeffnen("t1"));
    assert_eq!(zugestellt(&aus, "t1"), ["ada"]);
    let t = w.ticket("t1").expect("ticket");
    assert_eq!(t.stand, Stand::Zurueckgegeben);
    assert!(t.abnahme.is_none());
    assert!(t.vorige_abnahme.is_some());
}

#[test]
fn fortsetzen_kennt_drei_ziele() {
    let mut w = im_stand(Stand::Unterbrochen);
    let aus = tun(&mut w, &agent("haupt"), fortsetzen("t1"));
    assert_eq!(stand(&w, "t1"), Stand::Offen);
    assert_eq!(zugestellt(&aus, "t1"), ["ada"]);

    let mut w = im_stand(Stand::ZurAbnahme);
    tun(&mut w, &mensch(), unterbrechen("t1"));
    tun(&mut w, &mensch(), fortsetzen("t1"));
    assert_eq!(stand(&w, "t1"), Stand::ZurAbnahme);

    let mut w = im_stand(Stand::InPruefung);
    tun(&mut w, &Akteur::System, unterbrechen("t1"));
    let aus = tun(&mut w, &mensch(), fortsetzen("t1"));
    assert_eq!(stand(&w, "t1"), Stand::InPruefung);
    assert_eq!(zugestellt(&aus, "t1"), ["bob"]);
}

#[test]
fn stopp_unterbricht_laufende_tickets() {
    let mut w = im_stand(Stand::Laeuft);
    let stopp = Handlung::AgentZustand {
        agent: "ada".to_owned(),
        zustand: AgentZustand::Gestoppt,
    };
    tun(&mut w, &agent("haupt"), stopp);
    assert_eq!(stand(&w, "t1"), Stand::Unterbrochen);

    let mut w = im_stand(Stand::ZurAbnahme);
    tun(
        &mut w,
        &mensch(),
        Handlung::WeltZustand {
            zustand: WeltZustand::Gestoppt,
        },
    );
    assert_eq!(stand(&w, "t1"), Stand::Unterbrochen);
    assert_eq!(
        abgelehnt(&mut w, &mensch(), fortsetzen("t1")),
        Code::WeltSteht
    );
}

#[test]
fn bearbeiter_gibt_ab() {
    let mut w = im_stand(Stand::Laeuft);
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), umadressieren("t1", &["bob"])),
        Code::NichtBerechtigt
    );
    let aus = tun(&mut w, &agent("ada"), umadressieren("t1", &["bob"]));
    assert_eq!(zugestellt(&aus, "t1"), ["bob"]);
    let t = w.ticket("t1").expect("ticket");
    assert_eq!(t.stand, Stand::Offen);
    assert!(t.bearbeiter.is_none());
    tun(&mut w, &agent("bob"), uebernehmen("t1"));
}

#[test]
fn version_schuetzt_vor_veraltetem_stand() {
    let mut w = welt();
    assert_eq!(
        w.anwenden(&mensch(), neu("t1", &["ada"]), Some(1))
            .map_err(|e| e.code),
        Err(Code::VersionKonflikt)
    );
    tun(&mut w, &mensch(), neu("t1", &["ada"]));
    assert_eq!(w.ticket("t1").map(|t| t.version), Some(1));
    assert_eq!(
        w.anwenden(&agent("ada"), uebernehmen("t1"), Some(0))
            .map_err(|e| e.code),
        Err(Code::VersionKonflikt)
    );
    assert!(
        w.anwenden(&agent("ada"), uebernehmen("t1"), Some(1))
            .is_ok()
    );
    assert_eq!(w.ticket("t1").map(|t| t.version), Some(2));
    let welt_handlung = Handlung::DodSetzen { punkte: Vec::new() };
    assert_eq!(
        w.anwenden(&mensch(), welt_handlung, Some(0))
            .map_err(|e| e.code),
        Err(Code::VersionKonflikt)
    );
}

#[test]
fn wiederholung_eines_laufs_ist_gleich() {
    let mut w = im_stand(Stand::Laeuft);
    assert_eq!(
        tun(&mut w, &agent("ada"), uebernehmen("t1")),
        Vec::<Wirkung>::new()
    );
    tun(&mut w, &agent("ada"), ergebnis("t1"));
    let version = w.ticket("t1").map(|t| t.version);
    assert_eq!(
        tun(&mut w, &agent("ada"), ergebnis("t1")),
        Vec::<Wirkung>::new()
    );
    assert_eq!(w.ticket("t1").map(|t| t.version), version);
}

#[test]
fn definition_of_done_wird_bestaetigt() {
    let mut w = im_stand(Stand::ZurAbnahme);
    tun(
        &mut w,
        &agent("haupt"),
        Handlung::DodSetzen {
            punkte: vec!["Tests gruen".to_owned()],
        },
    );
    assert_eq!(abgelehnt(&mut w, &mensch(), abnehmen("t1")), Code::DodOffen);
    tun(
        &mut w,
        &mensch(),
        Handlung::Abnehmen {
            ticket: "t1".to_owned(),
            grund: AbnahmeGrund::Erledigt,
            bemerkung: None,
            dod_bestaetigt: true,
        },
    );
    assert_eq!(stand(&w, "t1"), Stand::Abgenommen);
}

#[test]
fn nachrichten_tragen_den_akteur() {
    let mut w = welt();
    let aus = tun(&mut w, &agent("ada"), kanal(&["bob", "ada"], "Hallo"));
    assert_eq!(
        aus,
        [Wirkung::Nachricht {
            empfaenger: "bob".to_owned(),
            nummer: 1,
        }]
    );
    assert_eq!(w.kanal()[0].von, agent("ada"));
    let direkt = Handlung::Senden {
        ziel: Ziel::Direkt(MENSCH.to_owned()),
        text: "Frage an dich".to_owned(),
    };
    tun(&mut w, &agent("ada"), direkt);
    assert_eq!(w.direktchat(MENSCH, "ada").len(), 1);
    assert_eq!(w.direktchat("ada", MENSCH)[0].nummer, 2);
    assert_eq!(
        abgelehnt(&mut w, &agent("ada"), kanal(&["eve"], "x")),
        Code::AgentUnbekannt
    );
}

#[test]
fn absender_hebt_das_risiko() {
    let mut w = welt();
    tun(&mut w, &agent("cleo"), neu("t1", &["ada"]));
    let heben = Handlung::RisikoSetzen {
        ticket: "t1".to_owned(),
        risiko: BTreeSet::from([Risiko::Zugangsdaten]),
    };
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), heben.clone()),
        Code::NichtBerechtigt
    );
    tun(&mut w, &agent("cleo"), heben);
    assert!(
        w.ticket("t1")
            .is_some_and(|t| t.risiko.contains(&Risiko::Zugangsdaten))
    );
}

#[test]
fn abhaengige_tickets_werden_frei() {
    let mut w = welt();
    tun(&mut w, &mensch(), neu("t1", &["ada"]));
    let Handlung::Anlegen(mut felder) = neu("t2", &["bob"]) else {
        unreachable!("neu builds an Anlegen");
    };
    felder.abhaengigkeiten = vec!["t1".to_owned()];
    tun(&mut w, &mensch(), Handlung::Anlegen(felder));
    assert_eq!(
        abgelehnt(&mut w, &agent("bob"), uebernehmen("t2")),
        Code::AbhaengigkeitOffen
    );
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
    tun(&mut w, &agent("ada"), ergebnis("t1"));
    let aus = tun(&mut w, &mensch(), abnehmen("t1"));
    assert!(aus.contains(&Wirkung::Zustellen {
        empfaenger: "bob".to_owned(),
        ticket: "t2".to_owned(),
        anlass: Anlass::Frei,
    }));
    tun(&mut w, &agent("bob"), uebernehmen("t2"));
}

#[test]
fn rueckgabe_aus_der_abnahme_und_neue_fassung() {
    let mut w = im_stand(Stand::Zurueckgegeben);
    tun(&mut w, &agent("ada"), uebernehmen("t1"));
    tun(&mut w, &agent("ada"), ergebnis("t1"));
    let t = w.ticket("t1").expect("ticket");
    assert_eq!(t.fassung, 2);
    assert_eq!(t.stand, Stand::ZurAbnahme);
}

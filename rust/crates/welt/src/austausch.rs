//! Agents, the state of the world, questions and messages (contract sections 2.3, 2.5 and 4.1).

use crate::daten::{
    Agent, AgentZustand, Akteur, Frage, FrageStand, Nachricht, Stufe, WeltZustand, Wirkung, Ziel,
};
use crate::fehler::{Antwort, Code, nein};
use crate::kern::{BEMERKUNG_MAX, TEXT_MAX, Welt, kennung_pruefen, paar, text_pruefen};
use crate::tickets::verlauf;

impl Welt {
    fn bekannt(&self, kennung: &str) -> bool {
        kennung == self.mensch || self.agenten.contains_key(kennung)
    }

    pub(crate) fn agent_anlegen(
        &mut self,
        a: &Akteur,
        kennung: String,
        stufe: Stufe,
        team: Option<String>,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let darf = matches!(a, Akteur::Mensch(_)) || self.ist_hauptagent(a);
        if !darf {
            return nein(
                Code::NichtBerechtigt,
                format!("{} darf keinen Agenten anlegen", a.kennung()),
            );
        }
        if stufe == Stufe::Hauptagent {
            return nein(
                Code::NichtBerechtigt,
                "Eine Welt hat genau einen Hauptagenten",
            );
        }
        self.agentenname_pruefen(&kennung)?;
        if let Some(name) = &team {
            kennung_pruefen(name, "Team")?;
        }
        self.agenten.insert(
            kennung.clone(),
            Agent {
                kennung,
                stufe,
                team,
                zustand: AgentZustand::Aktiv,
            },
        );
        verlauf(aus, None, "agent-angelegt", a);
        Ok(())
    }

    /// The human sets every agent; the main agent sets every agent except itself.
    pub(crate) fn agent_zustand(
        &mut self,
        a: &Akteur,
        agent: &str,
        zustand: AgentZustand,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        self.agent_holen(agent)?;
        let darf =
            matches!(a, Akteur::Mensch(_)) || (self.ist_hauptagent(a) && !a.ist_agent(agent));
        if !darf {
            return nein(
                Code::NichtBerechtigt,
                format!("{} darf den Zustand von {agent} nicht setzen", a.kennung()),
            );
        }
        if let Some(eintrag) = self.agenten.get_mut(agent) {
            eintrag.zustand = zustand;
        }
        if matches!(zustand, AgentZustand::Gestoppt | AgentZustand::Archiviert) {
            self.alle_unterbrechen(a, Some(agent), aus);
        }
        verlauf(aus, None, "agent-zustand", a);
        Ok(())
    }

    pub(crate) fn welt_zustand(
        &mut self,
        a: &Akteur,
        zustand: WeltZustand,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        if !matches!(a, Akteur::Mensch(_)) {
            return nein(
                Code::NichtBerechtigt,
                "Den Zustand der Welt setzt nur der Mensch",
            );
        }
        self.zustand = zustand;
        if zustand == WeltZustand::Gestoppt {
            self.alle_unterbrechen(a, None, aus);
        }
        verlauf(aus, None, "welt-zustand", a);
        Ok(())
    }

    pub(crate) fn dod_setzen(
        &mut self,
        a: &Akteur,
        punkte: Vec<String>,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let darf = matches!(a, Akteur::Mensch(_)) || self.ist_hauptagent(a);
        if !darf {
            return nein(
                Code::NichtBerechtigt,
                "Die Definition of Done setzen der Mensch und der Hauptagent",
            );
        }
        for punkt in &punkte {
            text_pruefen(
                punkt,
                BEMERKUNG_MAX,
                Code::TextFehlt,
                "Punkt der Definition of Done",
            )?;
        }
        self.dod = punkte;
        verlauf(aus, None, "dod", a);
        Ok(())
    }

    pub(crate) fn frage_stellen(
        &mut self,
        a: &Akteur,
        kennung: String,
        text: String,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        self.aktiv_pruefen(a)?;
        kennung_pruefen(&kennung, "Fragenkennung")?;
        if self.fragen.contains_key(&kennung) {
            return nein(
                Code::KennungBelegt,
                format!("Frage {kennung} gibt es schon"),
            );
        }
        text_pruefen(&text, TEXT_MAX, Code::TextFehlt, "Frage")?;
        aus.push(Wirkung::Frage {
            empfaenger: self.mensch.clone(),
            frage: kennung.clone(),
        });
        self.fragen.insert(
            kennung.clone(),
            Frage {
                kennung,
                von: a.clone(),
                text,
                stand: FrageStand::Offen,
                antwort: None,
            },
        );
        verlauf(aus, None, "frage", a);
        Ok(())
    }

    /// R-WELT-ANTWORT: only the human answers a question.
    pub(crate) fn frage_beantworten(
        &mut self,
        a: &Akteur,
        frage: &str,
        antwort: String,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        if !matches!(a, Akteur::Mensch(_)) {
            return nein(
                Code::NichtBerechtigt,
                "Eine Frage beantwortet nur der Mensch",
            );
        }
        text_pruefen(&antwort, TEXT_MAX, Code::TextFehlt, "Antwort")?;
        let Some(eintrag) = self.fragen.get_mut(frage) else {
            return nein(Code::FrageUnbekannt, format!("Frage {frage} gibt es nicht"));
        };
        if eintrag.stand != FrageStand::Offen {
            return nein(
                Code::FrageNichtOffen,
                format!("Frage {frage} ist nicht offen"),
            );
        }
        eintrag.stand = FrageStand::Beantwortet;
        eintrag.antwort = Some(antwort);
        if let Akteur::Agent(fragesteller) = &eintrag.von {
            aus.push(Wirkung::Antwort {
                empfaenger: fragesteller.clone(),
                frage: frage.to_owned(),
            });
        }
        self.frage_erledigt(frage, "beantwortet", a, aus);
        verlauf(aus, None, "frage-beantwortet", a);
        Ok(())
    }

    pub(crate) fn frage_zuruecknehmen(
        &mut self,
        a: &Akteur,
        frage: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let Some(eintrag) = self.fragen.get_mut(frage) else {
            return nein(Code::FrageUnbekannt, format!("Frage {frage} gibt es nicht"));
        };
        let darf = matches!(a, Akteur::Mensch(_)) || eintrag.von == *a;
        if !darf {
            return nein(
                Code::NichtBerechtigt,
                "Zuruecknehmen duerfen der Fragesteller und der Mensch",
            );
        }
        if eintrag.stand != FrageStand::Offen {
            return nein(
                Code::FrageNichtOffen,
                format!("Frage {frage} ist nicht offen"),
            );
        }
        eintrag.stand = FrageStand::Zurueckgenommen;
        self.frage_erledigt(frage, "frage-zurueckgenommen", a, aus);
        verlauf(aus, None, "frage-zurueckgenommen", a);
        Ok(())
    }

    /// R-WELT-ANTWORT: the sender of a message is always the actor; the action names no sender.
    pub(crate) fn senden(
        &mut self,
        a: &Akteur,
        ziel: Ziel,
        text: String,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        text_pruefen(&text, TEXT_MAX, Code::TextFehlt, "Nachricht")?;
        match ziel {
            Ziel::Kanal(empfaenger) => {
                if let Some(fremd) = empfaenger.iter().find(|k| !self.bekannt(k)) {
                    return nein(
                        Code::AgentUnbekannt,
                        format!("Empfaenger {fremd} gibt es nicht"),
                    );
                }
                self.letzte_nummer += 1;
                let nummer = self.letzte_nummer;
                for k in &empfaenger {
                    if k != a.kennung() {
                        aus.push(Wirkung::Nachricht {
                            empfaenger: k.clone(),
                            nummer,
                        });
                    }
                }
                self.kanal.push(Nachricht {
                    nummer,
                    von: a.clone(),
                    text,
                    empfaenger,
                });
            }
            Ziel::Direkt(mit) => {
                if !self.bekannt(&mit) {
                    return nein(
                        Code::AgentUnbekannt,
                        format!("Teilnehmer {mit} gibt es nicht"),
                    );
                }
                if mit == a.kennung() {
                    return nein(Code::NichtBerechtigt, "Ein Direktchat hat zwei Teilnehmer");
                }
                self.letzte_nummer += 1;
                let nummer = self.letzte_nummer;
                aus.push(Wirkung::Nachricht {
                    empfaenger: mit.clone(),
                    nummer,
                });
                self.direktchats
                    .entry(paar(a.kennung(), &mit))
                    .or_default()
                    .push(Nachricht {
                        nummer,
                        von: a.clone(),
                        text,
                        empfaenger: vec![mit],
                    });
            }
        }
        Ok(())
    }
}

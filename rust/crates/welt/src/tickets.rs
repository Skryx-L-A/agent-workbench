//! The ticket transitions (contract section 3) with their rights (section 4).
//!
//! Every transition first checks the state, then the rights, then the input. It works on a copy of the ticket and
//! stores it only at the end; the world as a whole is copied in `anwenden`, so a refusal changes nothing.

use std::collections::BTreeSet;

use crate::daten::{
    Abnahme, AbnahmeGrund, AbnahmeRolle, AgentZustand, Akteur, Anlass, Art, Ergebnis, FrageStand,
    Neu, Parken, Pruefung, Risiko, RisikoAbnahme, Stand, Ticket, Urteil, Weckbedingung,
    WeltZustand, Wirkung,
};
use crate::fehler::{Antwort, Code, nein};
use crate::kern::{
    BEMERKUNG_MAX, TEXT_MAX, TITEL_MAX, Welt, kennung_gueltig, kennung_pruefen, text_pruefen,
};

/// Writes one entry to the history.
pub(crate) fn verlauf(aus: &mut Vec<Wirkung>, ticket: Option<&str>, art: &'static str, a: &Akteur) {
    aus.push(Wirkung::Verlauf {
        ticket: ticket.map(str::to_owned),
        art,
        akteur: a.clone(),
    });
}

fn stand_pruefen(t: &Ticket, erlaubt: &[Stand], was: &str) -> Antwort<()> {
    if erlaubt.contains(&t.stand) {
        Ok(())
    } else {
        nein(
            Code::FalscherStand,
            format!(
                "Ticket {} ist {}; {was} ist nicht erlaubt",
                t.kennung,
                t.stand.als_text()
            ),
        )
    }
}

fn nicht_berechtigt<T>(a: &Akteur, was: &str) -> Antwort<T> {
    nein(
        Code::NichtBerechtigt,
        format!("{} darf {was} nicht", a.kennung()),
    )
}

/// A fresh ticket with empty fields; the caller sets the rest.
fn ticket_neu(kennung: String, titel: String, ziel: String, art: Art, absender: Akteur) -> Ticket {
    Ticket {
        kennung,
        titel,
        ziel,
        art,
        stand: Stand::Triage,
        absender,
        adressaten: Vec::new(),
        team: None,
        bearbeiter: None,
        rueckgabe_an: None,
        eltern: None,
        abhaengigkeiten: Vec::new(),
        risiko: BTreeSet::new(),
        ergebnis: None,
        fassung: 0,
        pruefung: None,
        abnahme: None,
        vorige_abnahme: None,
        parken: None,
        frage: None,
        herkunft: None,
        version: 0,
    }
}

/// R-WELT-PRUEFER-FREMD: why the reviewer is not independent, or none.
///
/// The assignee and the author of the result never review. For a ticket with a risk, the requester of the
/// review and the sender of the ticket do not count either (contract 3.3.2).
fn befangen(t: &Ticket, pruefer: &str, anfordernder: &Akteur) -> Option<&'static str> {
    let als_agent = Akteur::Agent(pruefer.to_owned());
    if t.bearbeiter.as_deref() == Some(pruefer)
        || t.ergebnis
            .as_ref()
            .is_some_and(|e| e.verfasser == als_agent)
    {
        return Some("Bearbeiter");
    }
    if t.risiko.is_empty() {
        return None;
    }
    if *anfordernder == als_agent {
        return Some("Anfordernder der Pruefung");
    }
    if t.absender == als_agent {
        return Some("Absender des Tickets");
    }
    None
}

/// The return target: the assignee, else the agent who wrote the result.
fn ziel_bearbeiter(t: &Ticket) -> Option<Vec<String>> {
    let verfasser = t.ergebnis.as_ref().and_then(|e| match &e.verfasser {
        Akteur::Agent(k) => Some(k.clone()),
        _ => None,
    });
    t.bearbeiter.clone().or(verfasser).map(|k| vec![k])
}

impl Welt {
    pub(crate) fn aktiv_pruefen(&self, a: &Akteur) -> Antwort<()> {
        let Akteur::Agent(k) = a else {
            return Ok(());
        };
        if self.agent_holen(k)?.zustand == AgentZustand::Aktiv {
            Ok(())
        } else {
            nein(Code::AgentNichtAktiv, format!("Agent {k} ist nicht aktiv"))
        }
    }

    fn eltern_pruefen(&self, eltern: &str, art: Art) -> Antwort<()> {
        let Some(e) = self.tickets.get(eltern) else {
            return nein(
                Code::ElternUngueltig,
                format!("Eltern {eltern} gibt es nicht"),
            );
        };
        if matches!(e.stand, Stand::Abgenommen | Stand::Verworfen) {
            return nein(
                Code::ElternUngueltig,
                format!("Eltern {eltern} traegt keine Kinder mehr"),
            );
        }
        // The allowed chains have at most three levels; a parent is set only at creation, so no cycle forms.
        if e.art.traegt(art) {
            Ok(())
        } else {
            nein(
                Code::ElternUngueltig,
                "Erlaubt ist nur vorhaben > story > task > subtask",
            )
        }
    }

    pub(crate) fn anlegen(&mut self, a: &Akteur, neu: Neu, aus: &mut Vec<Wirkung>) -> Antwort<()> {
        self.aktiv_pruefen(a)?;
        kennung_pruefen(&neu.kennung, "Ticketkennung")?;
        if self.tickets.contains_key(&neu.kennung) {
            return nein(
                Code::KennungBelegt,
                format!("Ticket {} gibt es schon", neu.kennung),
            );
        }
        text_pruefen(&neu.titel, TITEL_MAX, Code::TextFehlt, "Titel")?;
        if neu.ziel.chars().count() > TEXT_MAX {
            return nein(
                Code::ZuLang,
                format!("Ziel ist laenger als {TEXT_MAX} Zeichen"),
            );
        }
        let triage = neu.adressaten.is_empty() && neu.team.is_none();
        if !triage {
            self.adressaten_pruefen(&neu.adressaten, neu.team.as_deref())?;
        }
        if let Some(eltern) = &neu.eltern {
            self.eltern_pruefen(eltern, neu.art)?;
        }
        for abhaengigkeit in &neu.abhaengigkeiten {
            if *abhaengigkeit == neu.kennung {
                return nein(Code::Zyklus, "Ein Ticket haengt nicht von sich selbst ab");
            }
            self.ticket_holen(abhaengigkeit)?;
        }
        let mut t = ticket_neu(neu.kennung, neu.titel, neu.ziel, neu.art, a.clone());
        t.stand = if triage { Stand::Triage } else { Stand::Offen };
        t.adressaten = neu.adressaten;
        t.team = neu.team;
        t.eltern = neu.eltern;
        t.abhaengigkeiten = neu.abhaengigkeiten;
        t.risiko = neu.risiko;
        verlauf(aus, Some(t.kennung.as_str()), "angelegt", a);
        self.zustellen(&t, Anlass::Neu, aus);
        self.speichern(t);
        Ok(())
    }

    pub(crate) fn annehmen(
        &mut self,
        a: &Akteur,
        ticket: &str,
        adressaten: Vec<String>,
        team: Option<String>,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::Triage], "Annehmen")?;
        let darf = matches!(a, Akteur::Mensch(_)) || self.ist_hauptagent(a);
        if !darf {
            return nicht_berechtigt(a, "ein Triage-Ticket annehmen");
        }
        self.adressaten_pruefen(&adressaten, team.as_deref())?;
        t.adressaten = adressaten;
        t.team = team;
        t.rueckgabe_an = None;
        t.stand = Stand::Offen;
        verlauf(aus, Some(ticket), "angenommen", a);
        self.zustellen(&t, Anlass::Angenommen, aus);
        self.speichern(t);
        Ok(())
    }

    /// R-WELT-UEBERNAHME, R-WELT-RUECKGABE and R-WELT-STILLSTAND (contract 3.3.1).
    pub(crate) fn uebernehmen(
        &mut self,
        a: &Akteur,
        ticket: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        if self.zustand != WeltZustand::Laeuft {
            return nein(Code::WeltSteht, "Die Welt laeuft nicht; niemand uebernimmt");
        }
        let Akteur::Agent(k) = a else {
            return nicht_berechtigt(a, "ein Ticket uebernehmen");
        };
        let mut t = self.ticket_holen(ticket)?;
        if t.stand == Stand::Laeuft && t.bearbeiter.as_deref() == Some(k.as_str()) {
            return Ok(()); // the same agent again, after a lost answer
        }
        stand_pruefen(&t, &[Stand::Offen, Stand::Zurueckgegeben], "Uebernehmen")?;
        if self.agent_holen(k)?.zustand != AgentZustand::Aktiv {
            return nein(Code::AgentNichtAktiv, format!("Agent {k} ist nicht aktiv"));
        }
        for abhaengigkeit in &t.abhaengigkeiten {
            if self.ticket_holen(abhaengigkeit)?.stand != Stand::Abgenommen {
                return nein(
                    Code::AbhaengigkeitOffen,
                    format!("Abhaengigkeit {abhaengigkeit} ist nicht abgenommen"),
                );
            }
        }
        let besetzt = self
            .tickets
            .values()
            .any(|o| o.stand == Stand::Laeuft && o.bearbeiter.as_deref() == Some(k.as_str()));
        if besetzt {
            return nein(
                Code::Besetzt,
                format!("Agent {k} bearbeitet schon ein Ticket"),
            );
        }
        if !self.empfaenger(&t).contains(k) {
            return nein(
                Code::NichtAdressiert,
                format!("Ticket {ticket} geht nicht an {k}"),
            );
        }
        t.stand = Stand::Laeuft;
        t.bearbeiter = Some(k.clone());
        t.rueckgabe_an = None;
        t.ergebnis = None;
        t.pruefung = None;
        verlauf(aus, Some(ticket), "uebernommen", a);
        self.speichern(t);
        Ok(())
    }

    /// R-WELT-NUR-BEARBEITER: only the assignee writes the result.
    pub(crate) fn ergebnis(
        &mut self,
        a: &Akteur,
        ticket: &str,
        text: String,
        commit: Option<String>,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        let eigen = t.bearbeiter.as_deref().is_some_and(|b| a.ist_agent(b));
        let gleich = t
            .ergebnis
            .as_ref()
            .is_some_and(|e| e.text == text && e.commit == commit);
        if t.stand == Stand::ZurAbnahme && eigen && gleich {
            return Ok(()); // the same result again, after a lost answer
        }
        stand_pruefen(&t, &[Stand::Laeuft], "Ergebnis")?;
        if !eigen {
            return nicht_berechtigt(a, "das Ergebnis eines fremden Tickets schreiben");
        }
        text_pruefen(&text, TEXT_MAX, Code::TextFehlt, "Ergebnis")?;
        t.fassung += 1;
        t.ergebnis = Some(Ergebnis {
            text,
            commit,
            verfasser: a.clone(),
            fassung: t.fassung,
        });
        t.pruefung = None;
        t.stand = Stand::ZurAbnahme;
        aus.push(Wirkung::Ergebnis {
            empfaenger: t.absender.clone(),
            ticket: t.kennung.clone(),
            fassung: t.fassung,
        });
        verlauf(aus, Some(ticket), "ergebnis", a);
        self.speichern(t);
        Ok(())
    }

    /// True if `start` waiting for `ziel` closes a cycle over dependencies and waits.
    fn warte_zyklus(&self, start: &str, ziel: &str) -> Antwort<()> {
        self.ticket_holen(ziel)?;
        let mut offen = vec![ziel.to_owned()];
        let mut gesehen = BTreeSet::new();
        while let Some(k) = offen.pop() {
            if k == start {
                return nein(
                    Code::Zyklus,
                    format!("Warten auf {ziel} bildet einen Zyklus"),
                );
            }
            if gesehen.insert(k.clone())
                && let Some(t) = self.tickets.get(&k)
            {
                offen.extend(t.abhaengigkeiten.iter().cloned());
                if let Some(Parken {
                    bedingung: Weckbedingung::Ticket(w),
                    ..
                }) = &t.parken
                {
                    offen.push(w.clone());
                }
            }
        }
        Ok(())
    }

    pub(crate) fn parken(
        &mut self,
        a: &Akteur,
        ticket: &str,
        grund: String,
        bedingung: Weckbedingung,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::Laeuft], "Parken")?;
        let eigen = t.bearbeiter.as_deref().is_some_and(|b| a.ist_agent(b));
        if !eigen {
            return nicht_berechtigt(a, "ein fremdes Ticket parken");
        }
        text_pruefen(&grund, BEMERKUNG_MAX, Code::TextFehlt, "Grund")?;
        if let Weckbedingung::Ticket(w) = &bedingung {
            self.warte_zyklus(ticket, w)?;
        }
        t.parken = Some(Parken { grund, bedingung });
        t.stand = Stand::Wartet;
        verlauf(aus, Some(ticket), "geparkt", a);
        self.speichern(t);
        Ok(())
    }

    /// Opens a waiting ticket again for its return target (wake, answer, withdrawn question).
    fn aufwecken(
        &mut self,
        ticket: &str,
        anlass: Anlass,
        art: &'static str,
        a: &Akteur,
        aus: &mut Vec<Wirkung>,
    ) {
        let Some(mut t) = self.tickets.get(ticket).cloned() else {
            return;
        };
        t.parken = None;
        t.frage = None;
        t.rueckgabe_an = t.bearbeiter.take().map(|k| vec![k]);
        t.stand = Stand::Offen;
        verlauf(aus, Some(ticket), art, a);
        self.zustellen(&t, anlass, aus);
        self.speichern(t);
    }

    pub(crate) fn wecken(&mut self, jetzt: u64, aus: &mut Vec<Wirkung>) {
        let faellig: Vec<String> = self
            .tickets
            .values()
            .filter(|t| {
                t.stand == Stand::Wartet
                    && matches!(t.parken.as_ref().map(|p| &p.bedingung), Some(Weckbedingung::Zeit(z)) if *z <= jetzt)
            })
            .map(|t| t.kennung.clone())
            .collect();
        for k in faellig {
            self.aufwecken(&k, Anlass::Geweckt, "geweckt", &Akteur::System, aus);
        }
    }

    /// Wakes every ticket that waits for `erledigt` (approved or discarded).
    fn warte_aufloesen(&mut self, erledigt: &str, aus: &mut Vec<Wirkung>) {
        let wartende: Vec<String> = self
            .tickets
            .values()
            .filter(|t| {
                t.stand == Stand::Wartet
                    && matches!(t.parken.as_ref().map(|p| &p.bedingung), Some(Weckbedingung::Ticket(w)) if w == erledigt)
            })
            .map(|t| t.kennung.clone())
            .collect();
        for k in wartende {
            self.aufwecken(&k, Anlass::Geweckt, "geweckt", &Akteur::System, aus);
        }
    }

    /// Opens every ticket that waits for the question `frage` (answered or withdrawn).
    pub(crate) fn frage_erledigt(
        &mut self,
        frage: &str,
        art: &'static str,
        a: &Akteur,
        aus: &mut Vec<Wirkung>,
    ) {
        let haengend: Vec<String> = self
            .tickets
            .values()
            .filter(|t| t.stand == Stand::BrauchtDich && t.frage.as_deref() == Some(frage))
            .map(|t| t.kennung.clone())
            .collect();
        for k in haengend {
            self.aufwecken(&k, Anlass::Beantwortet, art, a, aus);
        }
    }

    pub(crate) fn braucht_dich(
        &mut self,
        a: &Akteur,
        ticket: &str,
        frage: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::Laeuft, Stand::Wartet], "Braucht-dich")?;
        let darf = matches!(a, Akteur::Mensch(_)) || self.ist_hauptagent(a);
        if !darf {
            return nicht_berechtigt(a, "ein Ticket an eine Frage haengen");
        }
        match self.fragen.get(frage) {
            None => return nein(Code::FrageUnbekannt, format!("Frage {frage} gibt es nicht")),
            Some(f) if f.stand != FrageStand::Offen => {
                return nein(
                    Code::FrageNichtOffen,
                    format!("Frage {frage} ist nicht offen"),
                );
            }
            Some(_) => {}
        }
        t.parken = None;
        t.frage = Some(frage.to_owned());
        t.stand = Stand::BrauchtDich;
        verlauf(aus, Some(ticket), "braucht-dich", a);
        self.speichern(t);
        Ok(())
    }

    pub(crate) fn pruefung_anfordern(
        &mut self,
        a: &Akteur,
        ticket: &str,
        pruefer: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::ZurAbnahme], "Pruefung anfordern")?;
        if !self.ist_abnehmer(a, &t) {
            return nicht_berechtigt(a, "eine Pruefung anfordern");
        }
        if self.agent_holen(pruefer)?.zustand != AgentZustand::Aktiv {
            return nein(
                Code::AgentNichtAktiv,
                format!("Pruefer {pruefer} ist nicht aktiv"),
            );
        }
        if t.pruefung
            .as_ref()
            .is_some_and(|p| p.fassung == t.fassung && p.urteil.is_some())
        {
            return nein(
                Code::FalscherStand,
                format!("Fassung {} ist schon geprueft", t.fassung),
            );
        }
        if let Some(grund) = befangen(&t, pruefer, a) {
            return nein(
                Code::PrueferBefangen,
                format!("Pruefer {pruefer} ist {grund}"),
            );
        }
        t.pruefung = Some(Pruefung {
            pruefer: pruefer.to_owned(),
            fassung: t.fassung,
            angefordert_von: a.clone(),
            urteil: None,
            notiz: None,
        });
        t.stand = Stand::InPruefung;
        aus.push(Wirkung::Zustellen {
            empfaenger: pruefer.to_owned(),
            ticket: ticket.to_owned(),
            anlass: Anlass::Pruefung,
        });
        verlauf(aus, Some(ticket), "pruefung-angefordert", a);
        self.speichern(t);
        Ok(())
    }

    pub(crate) fn pruefnotiz(
        &mut self,
        a: &Akteur,
        ticket: &str,
        urteil: Urteil,
        notiz: String,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::InPruefung], "Pruefnotiz")?;
        let Some(mut p) = t.pruefung.take() else {
            return nein(Code::FalscherStand, "Keine Pruefung angefordert");
        };
        if !a.ist_agent(&p.pruefer) || p.fassung != t.fassung {
            return nicht_berechtigt(a, "die Pruefnotiz schreiben");
        }
        text_pruefen(&notiz, BEMERKUNG_MAX, Code::TextFehlt, "Pruefnotiz")?;
        p.urteil = Some(urteil);
        p.notiz = Some(notiz);
        if let Akteur::Agent(anfordernder) = &p.angefordert_von {
            aus.push(Wirkung::Zustellen {
                empfaenger: anfordernder.clone(),
                ticket: ticket.to_owned(),
                anlass: Anlass::Geprueft,
            });
        }
        t.pruefung = Some(p);
        t.stand = Stand::ZurAbnahme;
        verlauf(aus, Some(ticket), "pruefnotiz", a);
        self.speichern(t);
        Ok(())
    }

    /// R-WELT-ABNAHME and R-WELT-RISIKO: in which role `a` approves, or why not (contract 4.3).
    fn abnahme_rolle(&self, a: &Akteur, t: &Ticket) -> Antwort<AbnahmeRolle> {
        if t.risiko.is_empty() {
            if !self.ist_abnehmer(a, t) {
                return nicht_berechtigt(a, "dieses Ticket abnehmen");
            }
            return Ok(if matches!(a, Akteur::Mensch(_)) {
                AbnahmeRolle::Mensch
            } else {
                AbnahmeRolle::Fuehrung
            });
        }
        if matches!(a, Akteur::Mensch(_)) {
            return Ok(AbnahmeRolle::Mensch);
        }
        let nur_mensch = || -> Antwort<AbnahmeRolle> {
            nein(
                Code::RisikoNurMensch,
                format!(
                    "Ticket {} traegt ein Risiko; es nimmt der Mensch oder der fremde Pruefer ab",
                    t.kennung
                ),
            )
        };
        if self.risiko_abnahme == RisikoAbnahme::Mensch {
            return nur_mensch();
        }
        let Akteur::Agent(k) = a else {
            return nur_mensch();
        };
        let Some(p) = &t.pruefung else {
            return nur_mensch();
        };
        if p.pruefer != *k || p.fassung != t.fassung || p.urteil.is_none() {
            return nur_mensch();
        }
        if let Some(grund) = befangen(t, k, &p.angefordert_von) {
            return nein(Code::PrueferBefangen, format!("Pruefer {k} ist {grund}"));
        }
        Ok(AbnahmeRolle::Pruefer)
    }

    pub(crate) fn abnehmen(
        &mut self,
        a: &Akteur,
        ticket: &str,
        grund: AbnahmeGrund,
        bemerkung: Option<String>,
        dod_bestaetigt: bool,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::ZurAbnahme], "Abnehmen")?;
        let rolle = self.abnahme_rolle(a, &t)?;
        let leer = bemerkung.as_deref().is_none_or(|b| b.trim().is_empty());
        if grund == AbnahmeGrund::Teilweise && leer {
            return nein(
                Code::BemerkungFehlt,
                "Die Abnahme mit Grund teilweise braucht eine Bemerkung",
            );
        }
        let maengel = t
            .pruefung
            .as_ref()
            .is_some_and(|p| p.fassung == t.fassung && p.urteil == Some(Urteil::Maengel));
        if maengel && leer {
            return nein(
                Code::BemerkungFehlt,
                "Die Abnahme trotz Maengeln braucht eine Bemerkung",
            );
        }
        if bemerkung
            .as_ref()
            .is_some_and(|b| b.chars().count() > BEMERKUNG_MAX)
        {
            return nein(
                Code::ZuLang,
                format!("Bemerkung ist laenger als {BEMERKUNG_MAX} Zeichen"),
            );
        }
        if !self.dod.is_empty() && !dod_bestaetigt {
            return nein(
                Code::DodOffen,
                "Die Abnahme bestaetigt die Definition of Done nicht",
            );
        }
        t.abnahme = Some(Abnahme {
            durch: a.clone(),
            rolle,
            grund,
            bemerkung,
            fassung: t.fassung,
        });
        t.stand = Stand::Abgenommen;
        verlauf(aus, Some(ticket), "abgenommen", a);
        self.speichern(t);
        if grund == AbnahmeGrund::Teilweise {
            self.rest_anlegen(ticket, a, aus)?;
        }
        self.warte_aufloesen(ticket, aus);
        self.eltern_fortschritt(ticket, aus);
        self.frei_melden(ticket, aus);
        Ok(())
    }

    /// The rest of a partial approval as a ticket of its own (contract 3.3.7).
    fn rest_anlegen(&mut self, herkunft: &str, a: &Akteur, aus: &mut Vec<Wirkung>) -> Antwort<()> {
        let alt = self.ticket_holen(herkunft)?;
        let frei = (1..100)
            .map(|n| {
                if n == 1 {
                    format!("{herkunft}-rest")
                } else {
                    format!("{herkunft}-rest-{n}")
                }
            })
            .find(|k| kennung_gueltig(k) && !self.tickets.contains_key(k));
        let Some(kennung) = frei else {
            return nein(
                Code::KennungBelegt,
                format!("Fuer den Rest von {herkunft} ist keine Kennung frei"),
            );
        };
        let bemerkung = alt
            .abnahme
            .as_ref()
            .and_then(|ab| ab.bemerkung.clone())
            .unwrap_or_default();
        let titel: String = format!("Rest von {herkunft}: {}", alt.titel)
            .chars()
            .take(TITEL_MAX)
            .collect();
        let ziel: String = format!("Rest aus der Abnahme von {herkunft}: {bemerkung}")
            .chars()
            .take(TEXT_MAX)
            .collect();
        let mut rest = ticket_neu(kennung, titel, ziel, alt.art, a.clone());
        rest.stand = if alt.adressaten.is_empty() && alt.team.is_none() {
            Stand::Triage
        } else {
            Stand::Offen
        };
        rest.eltern = alt.eltern.clone().filter(|e| {
            self.tickets
                .get(e)
                .is_some_and(|p| !matches!(p.stand, Stand::Abgenommen | Stand::Verworfen))
        });
        rest.adressaten = alt.adressaten;
        rest.team = alt.team;
        rest.risiko = alt.risiko;
        rest.herkunft = Some(herkunft.to_owned());
        verlauf(aus, Some(rest.kennung.as_str()), "rest-aus-abnahme", a);
        self.zustellen(&rest, Anlass::Neu, aus);
        self.speichern(rest);
        Ok(())
    }

    /// Contract 3.3.4: once the last child that is not discarded is approved, the parent goes to approval.
    fn eltern_fortschritt(&mut self, kind: &str, aus: &mut Vec<Wirkung>) {
        let Some(eltern_kennung) = self.tickets.get(kind).and_then(|t| t.eltern.clone()) else {
            return;
        };
        let Some(mut eltern) = self.tickets.get(&eltern_kennung).cloned() else {
            return;
        };
        if !matches!(
            eltern.stand,
            Stand::Triage | Stand::Offen | Stand::Zurueckgegeben
        ) {
            return;
        }
        let kinder: Vec<&Ticket> = self
            .tickets
            .values()
            .filter(|t| {
                t.eltern.as_deref() == Some(eltern_kennung.as_str()) && t.stand != Stand::Verworfen
            })
            .collect();
        if kinder.is_empty() || kinder.iter().any(|t| t.stand != Stand::Abgenommen) {
            return;
        }
        let namen: Vec<&str> = kinder.iter().map(|t| t.kennung.as_str()).collect();
        let text = format!("Alle Kinder abgenommen: {}", namen.join(", "));
        eltern.fassung += 1;
        eltern.ergebnis = Some(Ergebnis {
            text,
            commit: None,
            verfasser: Akteur::System,
            fassung: eltern.fassung,
        });
        eltern.pruefung = None;
        eltern.stand = Stand::ZurAbnahme;
        verlauf(
            aus,
            Some(eltern_kennung.as_str()),
            "kinder-fertig",
            &Akteur::System,
        );
        self.zustellen(&eltern, Anlass::KinderFertig, aus);
        self.speichern(eltern);
    }

    /// Delivers every ticket whose dependencies are all approved now that `erledigt` is.
    fn frei_melden(&self, erledigt: &str, aus: &mut Vec<Wirkung>) {
        for t in self.tickets.values() {
            let betroffen = t.abhaengigkeiten.iter().any(|d| d == erledigt)
                && matches!(t.stand, Stand::Offen | Stand::Zurueckgegeben);
            let alle = t.abhaengigkeiten.iter().all(|d| {
                self.tickets
                    .get(d)
                    .is_some_and(|o| o.stand == Stand::Abgenommen)
            });
            if betroffen && alle {
                self.zustellen(t, Anlass::Frei, aus);
            }
        }
    }

    pub(crate) fn zurueckgeben(
        &mut self,
        a: &Akteur,
        ticket: &str,
        bemerkung: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::ZurAbnahme], "Zurueckgeben")?;
        if !self.ist_abnehmer(a, &t) {
            return nicht_berechtigt(a, "dieses Ticket zurueckgeben");
        }
        text_pruefen(bemerkung, BEMERKUNG_MAX, Code::BemerkungFehlt, "Bemerkung")?;
        t.rueckgabe_an = ziel_bearbeiter(&t);
        t.bearbeiter = None;
        t.stand = Stand::Zurueckgegeben;
        verlauf(aus, Some(ticket), "zurueckgegeben", a);
        self.zustellen(&t, Anlass::Rueckgabe, aus);
        self.speichern(t);
        Ok(())
    }

    /// R-WELT-WIEDEROEFFNEN (contract 4.4).
    pub(crate) fn wieder_oeffnen(
        &mut self,
        a: &Akteur,
        ticket: &str,
        bemerkung: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::Abgenommen], "Wiederoeffnen")?;
        let vom_menschen = t
            .abnahme
            .as_ref()
            .is_some_and(|ab| matches!(ab.durch, Akteur::Mensch(_)));
        let pruefer = t
            .pruefung
            .as_ref()
            .is_some_and(|p| a.ist_agent(&p.pruefer) && p.fassung == t.fassung);
        let darf = matches!(a, Akteur::Mensch(_))
            || (!vom_menschen && (pruefer || self.ist_hauptagent(a)));
        if !darf {
            return nicht_berechtigt(a, "dieses Ticket wieder oeffnen");
        }
        text_pruefen(bemerkung, BEMERKUNG_MAX, Code::BemerkungFehlt, "Bemerkung")?;
        t.rueckgabe_an = ziel_bearbeiter(&t);
        t.bearbeiter = None;
        t.vorige_abnahme = t.abnahme.take();
        t.stand = Stand::Zurueckgegeben;
        verlauf(aus, Some(ticket), "wieder-geoeffnet", a);
        self.zustellen(&t, Anlass::Rueckgabe, aus);
        self.speichern(t);
        Ok(())
    }

    /// R-WELT-ENDSTAND: an approved ticket is never discarded, a discarded one stays so.
    pub(crate) fn verwerfen(
        &mut self,
        a: &Akteur,
        ticket: &str,
        grund: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        if matches!(t.stand, Stand::Abgenommen | Stand::Verworfen) {
            return nein(
                Code::FalscherStand,
                format!(
                    "Ticket {ticket} ist {}; es wird nicht verworfen",
                    t.stand.als_text()
                ),
            );
        }
        let darf = matches!(a, Akteur::Mensch(_)) || self.ist_hauptagent(a) || t.absender == *a;
        if !darf {
            return nicht_berechtigt(a, "dieses Ticket verwerfen");
        }
        text_pruefen(grund, BEMERKUNG_MAX, Code::TextFehlt, "Grund")?;
        t.stand = Stand::Verworfen;
        t.parken = None;
        t.frage = None;
        verlauf(aus, Some(ticket), "verworfen", a);
        self.speichern(t);
        self.warte_aufloesen(ticket, aus);
        let abhaengige: Vec<String> = self
            .tickets
            .values()
            .filter(|o| {
                o.stand != Stand::Verworfen && o.abhaengigkeiten.iter().any(|d| d == ticket)
            })
            .map(|o| o.kennung.clone())
            .collect();
        for k in &abhaengige {
            verlauf(aus, Some(k.as_str()), "abhaengigkeit-verworfen", a);
        }
        Ok(())
    }

    /// Contract 4.2.
    pub(crate) fn umadressieren(
        &mut self,
        a: &Akteur,
        ticket: &str,
        adressaten: Vec<String>,
        team: Option<String>,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        let mensch = matches!(a, Akteur::Mensch(_));
        let bearbeiter = t.bearbeiter.as_deref().is_some_and(|b| a.ist_agent(b));
        let fuehrt = t.absender == *a || self.ist_hauptagent(a);
        let darf = match t.stand {
            Stand::Laeuft => mensch || bearbeiter,
            Stand::Wartet | Stand::BrauchtDich => mensch || bearbeiter || fuehrt,
            Stand::Offen | Stand::Zurueckgegeben | Stand::Unterbrochen => mensch || fuehrt,
            Stand::Triage
            | Stand::ZurAbnahme
            | Stand::InPruefung
            | Stand::Abgenommen
            | Stand::Verworfen => {
                return stand_pruefen(
                    &t,
                    &[
                        Stand::Offen,
                        Stand::Zurueckgegeben,
                        Stand::Laeuft,
                        Stand::Wartet,
                        Stand::BrauchtDich,
                        Stand::Unterbrochen,
                    ],
                    "Umadressieren",
                );
            }
        };
        if !darf {
            return nicht_berechtigt(a, "dieses Ticket umadressieren");
        }
        self.adressaten_pruefen(&adressaten, team.as_deref())?;
        if t.stand == Stand::Laeuft {
            t.stand = Stand::Offen;
        }
        t.bearbeiter = None;
        t.rueckgabe_an = None;
        t.adressaten = adressaten;
        t.team = team;
        verlauf(aus, Some(ticket), "umadressiert", a);
        self.zustellen(&t, Anlass::Umadressiert, aus);
        self.speichern(t);
        Ok(())
    }

    /// R-WELT-RISIKO-SENKEN: only the human removes a risk value.
    pub(crate) fn risiko_setzen(
        &mut self,
        a: &Akteur,
        ticket: &str,
        risiko: BTreeSet<Risiko>,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        if matches!(t.stand, Stand::Abgenommen | Stand::Verworfen) {
            return nein(
                Code::FalscherStand,
                "Das Risiko aendert sich nur vor der Abnahme",
            );
        }
        if risiko == t.risiko {
            return Ok(());
        }
        let mensch = matches!(a, Akteur::Mensch(_));
        let senkt = t.risiko.iter().any(|r| !risiko.contains(r));
        if senkt && !mensch {
            return nicht_berechtigt(a, "das Risiko senken");
        }
        let darf = mensch || self.ist_hauptagent(a) || t.absender == *a;
        if !darf {
            return nicht_berechtigt(a, "das Risiko heben");
        }
        t.risiko = risiko;
        verlauf(aus, Some(ticket), "risiko", a);
        self.speichern(t);
        Ok(())
    }

    pub(crate) fn unterbrechen(
        &mut self,
        a: &Akteur,
        ticket: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(
            &t,
            &[Stand::Laeuft, Stand::ZurAbnahme, Stand::InPruefung],
            "Unterbrechen",
        )?;
        let darf = matches!(a, Akteur::System | Akteur::Mensch(_)) || self.ist_hauptagent(a);
        if !darf {
            return nicht_berechtigt(a, "dieses Ticket unterbrechen");
        }
        t.stand = Stand::Unterbrochen;
        verlauf(aus, Some(ticket), "unterbrochen", a);
        self.speichern(t);
        Ok(())
    }

    /// Interrupts every running ticket, or only those of the agent `nur`.
    pub(crate) fn alle_unterbrechen(
        &mut self,
        a: &Akteur,
        nur: Option<&str>,
        aus: &mut Vec<Wirkung>,
    ) {
        let ziele: Vec<String> = self
            .tickets
            .values()
            .filter(|t| {
                matches!(
                    t.stand,
                    Stand::Laeuft | Stand::ZurAbnahme | Stand::InPruefung
                ) && nur.is_none_or(|k| t.bearbeiter.as_deref() == Some(k))
            })
            .map(|t| t.kennung.clone())
            .collect();
        for k in ziele {
            if let Some(mut t) = self.tickets.get(&k).cloned() {
                t.stand = Stand::Unterbrochen;
                verlauf(aus, Some(k.as_str()), "unterbrochen", a);
                self.speichern(t);
            }
        }
    }

    /// Contract 3.3.9.
    pub(crate) fn fortsetzen(
        &mut self,
        a: &Akteur,
        ticket: &str,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        if self.zustand != WeltZustand::Laeuft {
            return nein(
                Code::WeltSteht,
                "Die Welt laeuft nicht; nichts wird fortgesetzt",
            );
        }
        let mut t = self.ticket_holen(ticket)?;
        stand_pruefen(&t, &[Stand::Unterbrochen], "Fortsetzen")?;
        let darf = matches!(a, Akteur::Mensch(_)) || self.ist_fuehrung(a, &t);
        if !darf {
            return nicht_berechtigt(a, "dieses Ticket fortsetzen");
        }
        let offene_pruefung = t
            .pruefung
            .as_ref()
            .filter(|p| p.fassung == t.fassung && p.urteil.is_none())
            .map(|p| p.pruefer.clone());
        if let Some(pruefer) = offene_pruefung {
            t.stand = Stand::InPruefung;
            aus.push(Wirkung::Zustellen {
                empfaenger: pruefer,
                ticket: ticket.to_owned(),
                anlass: Anlass::Fortgesetzt,
            });
        } else if t.ergebnis.is_some() {
            t.stand = Stand::ZurAbnahme;
        } else {
            t.stand = Stand::Offen;
            t.rueckgabe_an = t.bearbeiter.take().map(|k| vec![k]);
            self.zustellen(&t, Anlass::Fortgesetzt, aus);
        }
        verlauf(aus, Some(ticket), "fortgesetzt", a);
        self.speichern(t);
        Ok(())
    }
}

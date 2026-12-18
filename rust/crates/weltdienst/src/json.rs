//! Conversion between the types of the core `welt` and JSON values (contract section 6 and 10.3).
//!
//! The conversion is written by hand, so the core keeps no dependency. Every reader is strict: a missing field, a
//! field of the wrong kind or an unknown name is an error. Unknown extra fields are caught by the caller, which writes
//! the read value again and compares it with what it read (`ablage::datei_pruefen`).

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use welt::{
    Abnahme, AbnahmeGrund, AbnahmeRolle, Agent, AgentZustand, Akteur, Art, Ergebnis, Frage,
    FrageStand, Handlung, Nachricht, Neu, Parken, Pruefung, Risiko, RisikoAbnahme, Stand, Stufe,
    Ticket, Urteil, Weckbedingung, WeltZustand, Ziel,
};

/// The result of a conversion; the error is a text for people.
pub(crate) type J<T> = Result<T, String>;

// ---------------------------------------------------------------------------------------------------------------
// Access to fields
// ---------------------------------------------------------------------------------------------------------------

pub(crate) fn objekt<'a>(v: &'a Value, was: &str) -> J<&'a Map<String, Value>> {
    v.as_object()
        .ok_or_else(|| format!("{was} ist kein Objekt"))
}

pub(crate) fn feld<'a>(o: &'a Map<String, Value>, k: &str) -> J<&'a Value> {
    o.get(k).ok_or_else(|| format!("Feld {k} fehlt"))
}

fn als_text(v: &Value, k: &str) -> J<String> {
    v.as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("Feld {k} ist kein Text"))
}

pub(crate) fn text(o: &Map<String, Value>, k: &str) -> J<String> {
    als_text(feld(o, k)?, k)
}

fn text_oder_null(o: &Map<String, Value>, k: &str) -> J<Option<String>> {
    oder_null(o, k, |v| als_text(v, k))
}

fn texte_aus(v: &Value, k: &str) -> J<Vec<String>> {
    v.as_array()
        .ok_or_else(|| format!("Feld {k} ist keine Liste"))?
        .iter()
        .map(|e| als_text(e, k))
        .collect()
}

fn texte(o: &Map<String, Value>, k: &str) -> J<Vec<String>> {
    texte_aus(feld(o, k)?, k)
}

pub(crate) fn zahl(o: &Map<String, Value>, k: &str) -> J<u64> {
    feld(o, k)?
        .as_u64()
        .ok_or_else(|| format!("Feld {k} ist keine Zahl ab 0"))
}

fn zahl32(o: &Map<String, Value>, k: &str) -> J<u32> {
    u32::try_from(zahl(o, k)?).map_err(|_| format!("Feld {k} ist zu gross"))
}

fn wahr(o: &Map<String, Value>, k: &str) -> J<bool> {
    feld(o, k)?
        .as_bool()
        .ok_or_else(|| format!("Feld {k} ist kein Wahrheitswert"))
}

/// A field that is `null` or a value read by `lesen`. The field must be present.
pub(crate) fn oder_null<T>(
    o: &Map<String, Value>,
    k: &str,
    lesen: impl FnOnce(&Value) -> J<T>,
) -> J<Option<T>> {
    match feld(o, k)? {
        Value::Null => Ok(None),
        v => lesen(v).map(Some),
    }
}

fn liste<T>(v: &Value, k: &str, lesen: impl Fn(&Value) -> J<T>) -> J<Vec<T>> {
    v.as_array()
        .ok_or_else(|| format!("Feld {k} ist keine Liste"))?
        .iter()
        .map(lesen)
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// Names of the enumerations
// ---------------------------------------------------------------------------------------------------------------

fn name_aus<T: Copy>(alle: &[T], name: fn(T) -> &'static str, v: &Value, was: &str) -> J<T> {
    let s = v.as_str().ok_or_else(|| format!("{was} ist kein Text"))?;
    alle.iter()
        .copied()
        .find(|x| name(*x) == s)
        .ok_or_else(|| format!("{was} '{s}' ist unbekannt"))
}

const STUFEN: [Stufe; 3] = [Stufe::Hauptagent, Stufe::Teamleiter, Stufe::Mitglied];

fn stufe_name(s: Stufe) -> &'static str {
    match s {
        Stufe::Hauptagent => "hauptagent",
        Stufe::Teamleiter => "teamleiter",
        Stufe::Mitglied => "mitglied",
    }
}

const AGENT_ZUSTAENDE: [AgentZustand; 4] = [
    AgentZustand::Aktiv,
    AgentZustand::Pausiert,
    AgentZustand::Gestoppt,
    AgentZustand::Archiviert,
];

fn agent_zustand_name(z: AgentZustand) -> &'static str {
    match z {
        AgentZustand::Aktiv => "aktiv",
        AgentZustand::Pausiert => "pausiert",
        AgentZustand::Gestoppt => "gestoppt",
        AgentZustand::Archiviert => "archiviert",
    }
}

const WELT_ZUSTAENDE: [WeltZustand; 3] = [
    WeltZustand::Laeuft,
    WeltZustand::Pausiert,
    WeltZustand::Gestoppt,
];

fn welt_zustand_name(z: WeltZustand) -> &'static str {
    match z {
        WeltZustand::Laeuft => "laeuft",
        WeltZustand::Pausiert => "pausiert",
        WeltZustand::Gestoppt => "gestoppt",
    }
}

const ARTEN: [Art; 9] = [
    Art::Vorhaben,
    Art::Story,
    Art::Task,
    Art::Subtask,
    Art::Auftrag,
    Art::Fehler,
    Art::Recherche,
    Art::Pruefung,
    Art::SkillVorschlag,
];

fn art_name(a: Art) -> &'static str {
    match a {
        Art::Vorhaben => "vorhaben",
        Art::Story => "story",
        Art::Task => "task",
        Art::Subtask => "subtask",
        Art::Auftrag => "auftrag",
        Art::Fehler => "fehler",
        Art::Recherche => "recherche",
        Art::Pruefung => "pruefung",
        Art::SkillVorschlag => "skill_vorschlag",
    }
}

const RISIKEN: [Risiko; 3] = [
    Risiko::Schnittstelle,
    Risiko::Datenaufbau,
    Risiko::Zugangsdaten,
];

fn risiko_name(r: Risiko) -> &'static str {
    match r {
        Risiko::Schnittstelle => "schnittstelle",
        Risiko::Datenaufbau => "datenaufbau",
        Risiko::Zugangsdaten => "zugangsdaten",
    }
}

const URTEILE: [Urteil; 2] = [Urteil::Bestanden, Urteil::Maengel];

fn urteil_name(u: Urteil) -> &'static str {
    match u {
        Urteil::Bestanden => "bestanden",
        Urteil::Maengel => "maengel",
    }
}

const GRUENDE: [AbnahmeGrund; 2] = [AbnahmeGrund::Erledigt, AbnahmeGrund::Teilweise];

fn grund_name(g: AbnahmeGrund) -> &'static str {
    match g {
        AbnahmeGrund::Erledigt => "erledigt",
        AbnahmeGrund::Teilweise => "teilweise",
    }
}

const ROLLEN: [AbnahmeRolle; 3] = [
    AbnahmeRolle::Mensch,
    AbnahmeRolle::Pruefer,
    AbnahmeRolle::Fuehrung,
];

fn rolle_name(r: AbnahmeRolle) -> &'static str {
    match r {
        AbnahmeRolle::Mensch => "mensch",
        AbnahmeRolle::Pruefer => "pruefer",
        AbnahmeRolle::Fuehrung => "fuehrung",
    }
}

const RISIKO_ABNAHMEN: [RisikoAbnahme; 2] =
    [RisikoAbnahme::Mensch, RisikoAbnahme::PrueferOderMensch];

fn risiko_abnahme_name(r: RisikoAbnahme) -> &'static str {
    match r {
        RisikoAbnahme::Mensch => "mensch",
        RisikoAbnahme::PrueferOderMensch => "pruefer_oder_mensch",
    }
}

const FRAGE_STAENDE: [FrageStand; 3] = [
    FrageStand::Offen,
    FrageStand::Beantwortet,
    FrageStand::Zurueckgenommen,
];

fn frage_stand_name(s: FrageStand) -> &'static str {
    match s {
        FrageStand::Offen => "offen",
        FrageStand::Beantwortet => "beantwortet",
        FrageStand::Zurueckgenommen => "zurueckgenommen",
    }
}

fn stufe_aus(v: &Value) -> J<Stufe> {
    name_aus(&STUFEN, stufe_name, v, "Stufe")
}

fn agent_zustand_aus(v: &Value) -> J<AgentZustand> {
    name_aus(
        &AGENT_ZUSTAENDE,
        agent_zustand_name,
        v,
        "Zustand des Agenten",
    )
}

fn welt_zustand_aus(v: &Value) -> J<WeltZustand> {
    name_aus(&WELT_ZUSTAENDE, welt_zustand_name, v, "Zustand der Welt")
}

fn art_aus(v: &Value) -> J<Art> {
    name_aus(&ARTEN, art_name, v, "Art")
}

fn stand_aus(v: &Value) -> J<Stand> {
    name_aus(&Stand::ALLE, Stand::als_text, v, "Stand")
}

fn urteil_aus(v: &Value) -> J<Urteil> {
    name_aus(&URTEILE, urteil_name, v, "Urteil")
}

fn grund_aus(v: &Value) -> J<AbnahmeGrund> {
    name_aus(&GRUENDE, grund_name, v, "Grund der Abnahme")
}

fn rolle_aus(v: &Value) -> J<AbnahmeRolle> {
    name_aus(&ROLLEN, rolle_name, v, "Rolle der Abnahme")
}

fn risiko_abnahme_aus(v: &Value) -> J<RisikoAbnahme> {
    name_aus(
        &RISIKO_ABNAHMEN,
        risiko_abnahme_name,
        v,
        "Einstellung risiko_abnahme",
    )
}

fn frage_stand_aus(v: &Value) -> J<FrageStand> {
    name_aus(&FRAGE_STAENDE, frage_stand_name, v, "Stand der Frage")
}

fn risiko_json(risiko: &BTreeSet<Risiko>) -> Value {
    Value::from(risiko.iter().map(|r| risiko_name(*r)).collect::<Vec<_>>())
}

fn risiko_aus(o: &Map<String, Value>, k: &str) -> J<BTreeSet<Risiko>> {
    let werte = liste(feld(o, k)?, k, |v| {
        name_aus(&RISIKEN, risiko_name, v, "Risiko")
    })?;
    let menge: BTreeSet<Risiko> = werte.iter().copied().collect();
    if menge.len() == werte.len() {
        Ok(menge)
    } else {
        Err(format!("Feld {k} nennt ein Risiko doppelt"))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Records
// ---------------------------------------------------------------------------------------------------------------

/// An actor: `{"art": "mensch"|"admin"|"agent", "kennung": ...}` or `{"art": "system"}`.
pub(crate) fn akteur_json(a: &Akteur) -> Value {
    match a {
        Akteur::Mensch(k) => json!({"art": "mensch", "kennung": k}),
        Akteur::Admin(k) => json!({"art": "admin", "kennung": k}),
        Akteur::Agent(k) => json!({"art": "agent", "kennung": k}),
        Akteur::System => json!({"art": "system"}),
    }
}

pub(crate) fn akteur_aus(v: &Value) -> J<Akteur> {
    let o = objekt(v, "Akteur")?;
    match text(o, "art")?.as_str() {
        "mensch" => Ok(Akteur::Mensch(text(o, "kennung")?)),
        "admin" => Ok(Akteur::Admin(text(o, "kennung")?)),
        "agent" => Ok(Akteur::Agent(text(o, "kennung")?)),
        "system" => Ok(Akteur::System),
        art => Err(format!("Akteur der Art '{art}' ist unbekannt")),
    }
}

pub(crate) fn agent_json(a: &Agent) -> Value {
    json!({
        "kennung": a.kennung,
        "stufe": stufe_name(a.stufe),
        "team": a.team,
        "zustand": agent_zustand_name(a.zustand),
    })
}

pub(crate) fn agent_aus(v: &Value) -> J<Agent> {
    let o = objekt(v, "Agent")?;
    Ok(Agent {
        kennung: text(o, "kennung")?,
        stufe: stufe_aus(feld(o, "stufe")?)?,
        team: text_oder_null(o, "team")?,
        zustand: agent_zustand_aus(feld(o, "zustand")?)?,
    })
}

fn ergebnis_json(e: &Ergebnis) -> Value {
    json!({
        "text": e.text,
        "commit": e.commit,
        "verfasser": akteur_json(&e.verfasser),
        "fassung": e.fassung,
    })
}

fn ergebnis_aus(v: &Value) -> J<Ergebnis> {
    let o = objekt(v, "Ergebnis")?;
    Ok(Ergebnis {
        text: text(o, "text")?,
        commit: text_oder_null(o, "commit")?,
        verfasser: akteur_aus(feld(o, "verfasser")?)?,
        fassung: zahl32(o, "fassung")?,
    })
}

fn pruefung_json(p: &Pruefung) -> Value {
    json!({
        "pruefer": p.pruefer,
        "fassung": p.fassung,
        "angefordert_von": akteur_json(&p.angefordert_von),
        "urteil": p.urteil.map(urteil_name),
        "notiz": p.notiz,
    })
}

fn pruefung_aus(v: &Value) -> J<Pruefung> {
    let o = objekt(v, "Pruefung")?;
    Ok(Pruefung {
        pruefer: text(o, "pruefer")?,
        fassung: zahl32(o, "fassung")?,
        angefordert_von: akteur_aus(feld(o, "angefordert_von")?)?,
        urteil: oder_null(o, "urteil", urteil_aus)?,
        notiz: text_oder_null(o, "notiz")?,
    })
}

fn abnahme_json(a: &Abnahme) -> Value {
    json!({
        "durch": akteur_json(&a.durch),
        "rolle": rolle_name(a.rolle),
        "grund": grund_name(a.grund),
        "bemerkung": a.bemerkung,
        "fassung": a.fassung,
    })
}

fn abnahme_aus(v: &Value) -> J<Abnahme> {
    let o = objekt(v, "Abnahme")?;
    Ok(Abnahme {
        durch: akteur_aus(feld(o, "durch")?)?,
        rolle: rolle_aus(feld(o, "rolle")?)?,
        grund: grund_aus(feld(o, "grund")?)?,
        bemerkung: text_oder_null(o, "bemerkung")?,
        fassung: zahl32(o, "fassung")?,
    })
}

fn bedingung_json(b: &Weckbedingung) -> Value {
    match b {
        Weckbedingung::Zeit(zeit) => json!({"art": "zeit", "zeit": zeit}),
        Weckbedingung::Ticket(ticket) => json!({"art": "ticket", "ticket": ticket}),
    }
}

fn bedingung_aus(v: &Value) -> J<Weckbedingung> {
    let o = objekt(v, "Weckbedingung")?;
    match text(o, "art")?.as_str() {
        "zeit" => Ok(Weckbedingung::Zeit(zahl(o, "zeit")?)),
        "ticket" => Ok(Weckbedingung::Ticket(text(o, "ticket")?)),
        art => Err(format!("Weckbedingung der Art '{art}' ist unbekannt")),
    }
}

fn parken_json(p: &Parken) -> Value {
    json!({"grund": p.grund, "bedingung": bedingung_json(&p.bedingung)})
}

fn parken_aus(v: &Value) -> J<Parken> {
    let o = objekt(v, "Parken")?;
    Ok(Parken {
        grund: text(o, "grund")?,
        bedingung: bedingung_aus(feld(o, "bedingung")?)?,
    })
}

/// The ticket as a JSON object. The state of the ticket is stored as `ticket_stand`, never as `stand`: every file of
/// the store carries the stamp `stand` (contract 6.3), and the stamp would overwrite the state.
pub(crate) fn ticket_json(t: &Ticket) -> Value {
    json!({
        "kennung": t.kennung,
        "titel": t.titel,
        "ziel": t.ziel,
        "art": art_name(t.art),
        "ticket_stand": t.stand.als_text(),
        "absender": akteur_json(&t.absender),
        "adressaten": t.adressaten,
        "team": t.team,
        "bearbeiter": t.bearbeiter,
        "rueckgabe_an": t.rueckgabe_an,
        "eltern": t.eltern,
        "abhaengigkeiten": t.abhaengigkeiten,
        "risiko": risiko_json(&t.risiko),
        "ergebnis": t.ergebnis.as_ref().map(ergebnis_json),
        "fassung": t.fassung,
        "pruefung": t.pruefung.as_ref().map(pruefung_json),
        "abnahme": t.abnahme.as_ref().map(abnahme_json),
        "vorige_abnahme": t.vorige_abnahme.as_ref().map(abnahme_json),
        "parken": t.parken.as_ref().map(parken_json),
        "frage": t.frage,
        "herkunft": t.herkunft,
        "version": t.version,
    })
}

pub(crate) fn ticket_aus(v: &Value) -> J<Ticket> {
    let o = objekt(v, "Ticket")?;
    Ok(Ticket {
        kennung: text(o, "kennung")?,
        titel: text(o, "titel")?,
        ziel: text(o, "ziel")?,
        art: art_aus(feld(o, "art")?)?,
        stand: stand_aus(feld(o, "ticket_stand")?)?,
        absender: akteur_aus(feld(o, "absender")?)?,
        adressaten: texte(o, "adressaten")?,
        team: text_oder_null(o, "team")?,
        bearbeiter: text_oder_null(o, "bearbeiter")?,
        rueckgabe_an: oder_null(o, "rueckgabe_an", |v| texte_aus(v, "rueckgabe_an"))?,
        eltern: text_oder_null(o, "eltern")?,
        abhaengigkeiten: texte(o, "abhaengigkeiten")?,
        risiko: risiko_aus(o, "risiko")?,
        ergebnis: oder_null(o, "ergebnis", ergebnis_aus)?,
        fassung: zahl32(o, "fassung")?,
        pruefung: oder_null(o, "pruefung", pruefung_aus)?,
        abnahme: oder_null(o, "abnahme", abnahme_aus)?,
        vorige_abnahme: oder_null(o, "vorige_abnahme", abnahme_aus)?,
        parken: oder_null(o, "parken", parken_aus)?,
        frage: text_oder_null(o, "frage")?,
        herkunft: text_oder_null(o, "herkunft")?,
        version: zahl(o, "version")?,
    })
}

/// The question as a JSON object; its state is stored as `frage_stand` for the same reason as `ticket_stand`.
pub(crate) fn frage_json(f: &Frage) -> Value {
    json!({
        "kennung": f.kennung,
        "von": akteur_json(&f.von),
        "text": f.text,
        "frage_stand": frage_stand_name(f.stand),
        "antwort": f.antwort,
    })
}

pub(crate) fn frage_aus(v: &Value) -> J<Frage> {
    let o = objekt(v, "Frage")?;
    Ok(Frage {
        kennung: text(o, "kennung")?,
        von: akteur_aus(feld(o, "von")?)?,
        text: text(o, "text")?,
        stand: frage_stand_aus(feld(o, "frage_stand")?)?,
        antwort: text_oder_null(o, "antwort")?,
    })
}

pub(crate) fn nachricht_json(n: &Nachricht) -> Value {
    json!({
        "nummer": n.nummer,
        "von": akteur_json(&n.von),
        "text": n.text,
        "empfaenger": n.empfaenger,
    })
}

pub(crate) fn nachricht_aus(v: &Value) -> J<Nachricht> {
    let o = objekt(v, "Nachricht")?;
    Ok(Nachricht {
        nummer: zahl(o, "nummer")?,
        von: akteur_aus(feld(o, "von")?)?,
        text: text(o, "text")?,
        empfaenger: texte(o, "empfaenger")?,
    })
}

pub(crate) fn nachrichten_json(liste: &[Nachricht]) -> Value {
    Value::from(liste.iter().map(nachricht_json).collect::<Vec<_>>())
}

pub(crate) fn nachrichten_aus(o: &Map<String, Value>, k: &str) -> J<Vec<Nachricht>> {
    liste(feld(o, k)?, k, nachricht_aus)
}

pub(crate) fn agenten_aus(o: &Map<String, Value>, k: &str) -> J<Vec<Agent>> {
    liste(feld(o, k)?, k, agent_aus)
}

pub(crate) fn welt_zustand_json(z: WeltZustand) -> &'static str {
    welt_zustand_name(z)
}

pub(crate) fn welt_zustand_feld(o: &Map<String, Value>, k: &str) -> J<WeltZustand> {
    welt_zustand_aus(feld(o, k)?)
}

pub(crate) fn risiko_abnahme_json(r: RisikoAbnahme) -> &'static str {
    risiko_abnahme_name(r)
}

pub(crate) fn risiko_abnahme_feld(o: &Map<String, Value>, k: &str) -> J<RisikoAbnahme> {
    risiko_abnahme_aus(feld(o, k)?)
}

pub(crate) fn texte_feld(o: &Map<String, Value>, k: &str) -> J<Vec<String>> {
    texte(o, k)
}

fn neu_json(n: &Neu) -> Value {
    json!({
        "art": "anlegen",
        "kennung": n.kennung,
        "titel": n.titel,
        "ziel": n.ziel,
        "ticket_art": art_name(n.art),
        "adressaten": n.adressaten,
        "team": n.team,
        "eltern": n.eltern,
        "abhaengigkeiten": n.abhaengigkeiten,
        "risiko": risiko_json(&n.risiko),
    })
}

fn neu_aus(o: &Map<String, Value>) -> J<Neu> {
    Ok(Neu {
        kennung: text(o, "kennung")?,
        titel: text(o, "titel")?,
        ziel: text(o, "ziel")?,
        art: art_aus(feld(o, "ticket_art")?)?,
        adressaten: texte(o, "adressaten")?,
        team: text_oder_null(o, "team")?,
        eltern: text_oder_null(o, "eltern")?,
        abhaengigkeiten: texte(o, "abhaengigkeiten")?,
        risiko: risiko_aus(o, "risiko")?,
    })
}

fn ziel_json(z: &Ziel) -> Value {
    match z {
        Ziel::Kanal(empfaenger) => json!({"art": "kanal", "empfaenger": empfaenger}),
        Ziel::Direkt(mit) => json!({"art": "direkt", "mit": mit}),
    }
}

fn ziel_aus(v: &Value) -> J<Ziel> {
    let o = objekt(v, "Ziel")?;
    match text(o, "art")?.as_str() {
        "kanal" => Ok(Ziel::Kanal(texte(o, "empfaenger")?)),
        "direkt" => Ok(Ziel::Direkt(text(o, "mit")?)),
        art => Err(format!("Ziel der Art '{art}' ist unbekannt")),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------------------------------------------

/// An action as `{"art": <name>, ...fields}`. The names are the variants in lower case with `_`.
#[allow(clippy::too_many_lines, reason = "one arm per action of the core")]
pub(crate) fn handlung_json(h: &Handlung) -> Value {
    match h {
        Handlung::Anlegen(neu) => neu_json(neu),
        Handlung::Annehmen {
            ticket,
            adressaten,
            team,
        } => json!({"art": "annehmen", "ticket": ticket, "adressaten": adressaten, "team": team}),
        Handlung::Uebernehmen { ticket } => json!({"art": "uebernehmen", "ticket": ticket}),
        Handlung::Ergebnis {
            ticket,
            text,
            commit,
        } => json!({"art": "ergebnis", "ticket": ticket, "text": text, "commit": commit}),
        Handlung::Parken {
            ticket,
            grund,
            bedingung,
        } => json!({
            "art": "parken",
            "ticket": ticket,
            "grund": grund,
            "bedingung": bedingung_json(bedingung),
        }),
        Handlung::Wecken { jetzt } => json!({"art": "wecken", "jetzt": jetzt}),
        Handlung::BrauchtDich { ticket, frage } => {
            json!({"art": "braucht_dich", "ticket": ticket, "frage": frage})
        }
        Handlung::PruefungAnfordern { ticket, pruefer } => {
            json!({"art": "pruefung_anfordern", "ticket": ticket, "pruefer": pruefer})
        }
        Handlung::Pruefnotiz {
            ticket,
            urteil,
            notiz,
        } => json!({
            "art": "pruefnotiz",
            "ticket": ticket,
            "urteil": urteil_name(*urteil),
            "notiz": notiz,
        }),
        Handlung::Abnehmen {
            ticket,
            grund,
            bemerkung,
            dod_bestaetigt,
        } => json!({
            "art": "abnehmen",
            "ticket": ticket,
            "grund": grund_name(*grund),
            "bemerkung": bemerkung,
            "dod_bestaetigt": dod_bestaetigt,
        }),
        Handlung::Zurueckgeben { ticket, bemerkung } => {
            json!({"art": "zurueckgeben", "ticket": ticket, "bemerkung": bemerkung})
        }
        Handlung::WiederOeffnen { ticket, bemerkung } => {
            json!({"art": "wieder_oeffnen", "ticket": ticket, "bemerkung": bemerkung})
        }
        Handlung::Verwerfen { ticket, grund } => {
            json!({"art": "verwerfen", "ticket": ticket, "grund": grund})
        }
        Handlung::Umadressieren {
            ticket,
            adressaten,
            team,
        } => {
            json!({"art": "umadressieren", "ticket": ticket, "adressaten": adressaten, "team": team})
        }
        Handlung::RisikoSetzen { ticket, risiko } => {
            json!({"art": "risiko_setzen", "ticket": ticket, "risiko": risiko_json(risiko)})
        }
        Handlung::Unterbrechen { ticket } => json!({"art": "unterbrechen", "ticket": ticket}),
        Handlung::Fortsetzen { ticket } => json!({"art": "fortsetzen", "ticket": ticket}),
        Handlung::AgentAnlegen {
            kennung,
            stufe,
            team,
        } => json!({
            "art": "agent_anlegen",
            "kennung": kennung,
            "stufe": stufe_name(*stufe),
            "team": team,
        }),
        Handlung::AgentZustand { agent, zustand } => json!({
            "art": "agent_zustand",
            "agent": agent,
            "zustand": agent_zustand_name(*zustand),
        }),
        Handlung::WeltZustand { zustand } => {
            json!({"art": "welt_zustand", "zustand": welt_zustand_name(*zustand)})
        }
        Handlung::DodSetzen { punkte } => json!({"art": "dod_setzen", "punkte": punkte}),
        Handlung::RisikoAbnahmeSetzen { wert } => {
            json!({"art": "risiko_abnahme_setzen", "wert": risiko_abnahme_name(*wert)})
        }
        Handlung::FrageStellen { kennung, text } => {
            json!({"art": "frage_stellen", "kennung": kennung, "text": text})
        }
        Handlung::FrageBeantworten { frage, antwort } => {
            json!({"art": "frage_beantworten", "frage": frage, "antwort": antwort})
        }
        Handlung::FrageZuruecknehmen { frage } => {
            json!({"art": "frage_zuruecknehmen", "frage": frage})
        }
        Handlung::Senden { ziel, text } => {
            json!({"art": "senden", "ziel": ziel_json(ziel), "text": text})
        }
    }
}

/// Reads an action written by [`handlung_json`].
pub(crate) fn handlung_aus(v: &Value) -> J<Handlung> {
    let o = objekt(v, "Handlung")?;
    let art = text(o, "art")?;
    if let Some(h) = ticket_handlung_aus(&art, o)? {
        return Ok(h);
    }
    welt_handlung_aus(&art, o)
}

/// The actions on one ticket; `None` for every other name.
fn ticket_handlung_aus(art: &str, o: &Map<String, Value>) -> J<Option<Handlung>> {
    let ticket = || text(o, "ticket");
    let h = match art {
        "anlegen" => Handlung::Anlegen(Box::new(neu_aus(o)?)),
        "annehmen" => Handlung::Annehmen {
            ticket: ticket()?,
            adressaten: texte(o, "adressaten")?,
            team: text_oder_null(o, "team")?,
        },
        "uebernehmen" => Handlung::Uebernehmen { ticket: ticket()? },
        "ergebnis" => Handlung::Ergebnis {
            ticket: ticket()?,
            text: text(o, "text")?,
            commit: text_oder_null(o, "commit")?,
        },
        "parken" => Handlung::Parken {
            ticket: ticket()?,
            grund: text(o, "grund")?,
            bedingung: bedingung_aus(feld(o, "bedingung")?)?,
        },
        "braucht_dich" => Handlung::BrauchtDich {
            ticket: ticket()?,
            frage: text(o, "frage")?,
        },
        "pruefung_anfordern" => Handlung::PruefungAnfordern {
            ticket: ticket()?,
            pruefer: text(o, "pruefer")?,
        },
        "pruefnotiz" => Handlung::Pruefnotiz {
            ticket: ticket()?,
            urteil: urteil_aus(feld(o, "urteil")?)?,
            notiz: text(o, "notiz")?,
        },
        "abnehmen" => Handlung::Abnehmen {
            ticket: ticket()?,
            grund: grund_aus(feld(o, "grund")?)?,
            bemerkung: text_oder_null(o, "bemerkung")?,
            dod_bestaetigt: wahr(o, "dod_bestaetigt")?,
        },
        "zurueckgeben" => Handlung::Zurueckgeben {
            ticket: ticket()?,
            bemerkung: text(o, "bemerkung")?,
        },
        "wieder_oeffnen" => Handlung::WiederOeffnen {
            ticket: ticket()?,
            bemerkung: text(o, "bemerkung")?,
        },
        "verwerfen" => Handlung::Verwerfen {
            ticket: ticket()?,
            grund: text(o, "grund")?,
        },
        "umadressieren" => Handlung::Umadressieren {
            ticket: ticket()?,
            adressaten: texte(o, "adressaten")?,
            team: text_oder_null(o, "team")?,
        },
        "risiko_setzen" => Handlung::RisikoSetzen {
            ticket: ticket()?,
            risiko: risiko_aus(o, "risiko")?,
        },
        "unterbrechen" => Handlung::Unterbrechen { ticket: ticket()? },
        "fortsetzen" => Handlung::Fortsetzen { ticket: ticket()? },
        _ => return Ok(None),
    };
    Ok(Some(h))
}

/// The actions on the world, its agents, questions and messages.
fn welt_handlung_aus(art: &str, o: &Map<String, Value>) -> J<Handlung> {
    Ok(match art {
        "wecken" => Handlung::Wecken {
            jetzt: zahl(o, "jetzt")?,
        },
        "agent_anlegen" => Handlung::AgentAnlegen {
            kennung: text(o, "kennung")?,
            stufe: stufe_aus(feld(o, "stufe")?)?,
            team: text_oder_null(o, "team")?,
        },
        "agent_zustand" => Handlung::AgentZustand {
            agent: text(o, "agent")?,
            zustand: agent_zustand_aus(feld(o, "zustand")?)?,
        },
        "welt_zustand" => Handlung::WeltZustand {
            zustand: welt_zustand_aus(feld(o, "zustand")?)?,
        },
        "dod_setzen" => Handlung::DodSetzen {
            punkte: texte(o, "punkte")?,
        },
        "risiko_abnahme_setzen" => Handlung::RisikoAbnahmeSetzen {
            wert: risiko_abnahme_aus(feld(o, "wert")?)?,
        },
        "frage_stellen" => Handlung::FrageStellen {
            kennung: text(o, "kennung")?,
            text: text(o, "text")?,
        },
        "frage_beantworten" => Handlung::FrageBeantworten {
            frage: text(o, "frage")?,
            antwort: text(o, "antwort")?,
        },
        "frage_zuruecknehmen" => Handlung::FrageZuruecknehmen {
            frage: text(o, "frage")?,
        },
        "senden" => Handlung::Senden {
            ziel: ziel_aus(feld(o, "ziel")?)?,
            text: text(o, "text")?,
        },
        art => return Err(format!("Handlung der Art '{art}' ist unbekannt")),
    })
}

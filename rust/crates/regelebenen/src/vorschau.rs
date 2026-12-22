//! Preview of a candidate version of the rules (A216; contract `rust/spec/regelebenen/README.md`, section 15.28).
//!
//! An admin compares the active [`Stand`] with a candidate [`Stand`] without activating it. For each test context the report lists
//! the keys whose effective value changes: the value before, the value after, the level that decides each of them, the rule of the
//! key and whether the change tightens or loosens. A pure function: it opens no file, reads no clock and changes neither state.
//!
//! SECURITY (fail closed):
//! - Only an admin of the active state may ask; a candidate that names the asker as admin gives nothing.
//! - A candidate with one value that [`setzen`] would refuse gives an error and no partial report.
//! - The report holds only the contexts that the admin may see ([`Bereich`]); it names how many it left out, not which.

use serde_json::{Map, Value, json};

use crate::einstellung::{Einstellungen, Stand, setzen, sicht};
use crate::katalog::{self, Eintrag, Richtung};

/// Most contexts of one preview.
pub const KONTEXTE_MAX: usize = 256;

/// The imagined member of a team or of no team (a context without `person`). It is no real person: it is taken out of both states
/// before it is evaluated.
const GAST: &str = "ps_00000000000000000000000000000000";
/// The admin that replays the values of a candidate through [`setzen`].
const PRUEFER: &str = "ps_ffffffffffffffffffffffffffffffff";

/// The fields of a context in its JSON form.
const KONTEXT_FELDER: [&str; 4] = ["person", "team", "kunde", "projekt"];

/// One test context (15.28.2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pruefkontext {
    /// A person (pseudonym): the groups of the person in each state and the level of the person count.
    pub person: Option<String>,
    /// A team (key of a group): an imagined member of the group, so only the company and the group count. Not together with `person`.
    pub team: Option<String>,
    /// A customer (identifier): adds the values that hang on the customer.
    pub kunde: Option<String>,
    /// A project (identifier): adds the values that hang on the project.
    pub projekt: Option<String>,
}

impl Pruefkontext {
    /// The context as JSON, as the report carries it: only the fields that are set.
    #[must_use]
    pub fn als_wert(&self) -> Value {
        let mut o = Map::new();
        for (name, feld) in
            KONTEXT_FELDER
                .iter()
                .zip([&self.person, &self.team, &self.kunde, &self.projekt])
        {
            if let Some(w) = feld {
                o.insert((*name).to_owned(), Value::from(w.as_str()));
            }
        }
        Value::Object(o)
    }

    /// The context from its JSON form: an object with at least one of `person`, `team`, `kunde`, `projekt`, no other field, each a text.
    /// `None` for any other form. The forms of the texts are checked by [`vorschau`].
    #[must_use]
    pub fn aus_wert(w: &Value) -> Option<Pruefkontext> {
        let o = w.as_object()?;
        if o.keys().any(|k| !KONTEXT_FELDER.contains(&k.as_str())) {
            return None;
        }
        let text = |name: &str| match o.get(name) {
            None => Some(None),
            Some(Value::String(s)) => Some(Some(s.clone())),
            Some(_) => None,
        };
        Some(Pruefkontext {
            person: text("person")?,
            team: text("team")?,
            kunde: text("kunde")?,
            projekt: text("projekt")?,
        })
    }

    /// `true` if the form is valid: at least one field, not `person` and `team` together, each field in its form.
    fn gueltig(&self) -> bool {
        let gut =
            |f: &Option<String>, pruefung: fn(&str) -> bool| f.as_deref().is_none_or(pruefung);
        (self.person.is_some()
            || self.team.is_some()
            || self.kunde.is_some()
            || self.projekt.is_some())
            && !(self.person.is_some() && self.team.is_some())
            && gut(&self.person, katalog::ist_pseudonym)
            && gut(&self.team, katalog::ist_kennung)
            && gut(&self.kunde, katalog::ist_kennung)
            && gut(&self.projekt, katalog::ist_kennung)
    }
}

/// What an admin may see (15.28.4). The contract names no scope of an admin, so the caller hands it in, as it hands in `wer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bereich {
    /// The whole company: every context. Every admin of the pilot has it (15.2: all admins are admins of the company).
    Firma,
    /// Only these teams (keys of groups): a context with one of them as `team`, or with a `person` that one of them lists in the active
    /// state. A context with only `kunde` or `projekt` is out of reach. The key `leseklassen` is not shown, because it names other
    /// persons.
    Teams(Vec<String>),
}

impl Bereich {
    fn sieht(&self, aktiv: &Stand, k: &Pruefkontext) -> bool {
        match self {
            Bereich::Firma => true,
            Bereich::Teams(teams) => {
                if let Some(t) = &k.team {
                    teams.contains(t)
                } else if let Some(p) = &k.person {
                    aktiv
                        .gruppen_des(p)
                        .iter()
                        .any(|g| teams.iter().any(|t| t == g))
                } else {
                    false
                }
            }
        }
    }
}

/// The kind of a change (15.28.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wirkung {
    /// The new value is stricter: it opens nothing that was shut.
    Strenger,
    /// The new value is looser: it opens something that was shut.
    Lockerer,
    /// Another value that is neither or both, or a free choice.
    Geaendert,
}

impl Wirkung {
    /// The fixed text.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Wirkung::Strenger => "strenger",
            Wirkung::Lockerer => "lockerer",
            Wirkung::Geaendert => "geaendert",
        }
    }
}

/// One side of a change: the effective value and the level that decides it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entscheidung {
    /// The effective value.
    pub wert: Value,
    /// `firma`, `gruppe <schluessel>` or `nutzer`.
    pub herkunft: String,
}

/// One key of one context whose effective value changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Aenderung {
    /// The key of the catalogue, or for a value that hangs on a customer or a project the key and the identifier, for example
    /// `kosten.budgets/projekt/p-eins` (15.28.3).
    pub schluessel: String,
    /// The decision of the active state.
    pub vorher: Entscheidung,
    /// The decision of the candidate.
    pub nachher: Entscheidung,
    /// Tightens, loosens or only changes.
    pub wirkung: Wirkung,
    /// The rule of the key (the direction of 5.2): `frei`, `schnitt`, `aus_strenger`, `nur_firma`, `fest` or `vereinigung`.
    pub regel: &'static str,
}

/// The changes of one context.
#[derive(Debug, Clone, PartialEq)]
pub struct Kontextbericht {
    /// The context as asked.
    pub kontext: Pruefkontext,
    /// The changed keys in the order of the catalogue; empty if nothing changes for this context.
    pub aenderungen: Vec<Aenderung>,
}

/// The report of a preview (15.28.3).
#[derive(Debug, Clone, PartialEq)]
pub struct Vorschau {
    /// The check sum of the active state at the time of the preview ([`pruefsumme`]).
    pub aktiv: String,
    /// The check sum of the candidate.
    pub kandidat: String,
    /// How many of the asked contexts the admin may not see; they are not in `kontexte`.
    pub nicht_einsehbar: usize,
    /// The contexts the admin may see, in the order asked.
    pub kontexte: Vec<Kontextbericht>,
}

impl Vorschau {
    /// The report as JSON, as the cases of `faelle-vorschau/` expect it.
    #[must_use]
    pub fn als_wert(&self) -> Value {
        let seite = |e: &Entscheidung| json!({"wert": e.wert, "herkunft": e.herkunft});
        let kontexte: Vec<Value> = self
            .kontexte
            .iter()
            .map(|k| {
                let aenderungen: Vec<Value> = k
                    .aenderungen
                    .iter()
                    .map(|a| {
                        json!({"schluessel": a.schluessel, "vorher": seite(&a.vorher), "nachher": seite(&a.nachher),
                               "wirkung": a.wirkung.text(), "regel": a.regel})
                    })
                    .collect();
                json!({"kontext": k.kontext.als_wert(), "aenderungen": aenderungen})
            })
            .collect();
        json!({"aktiv": self.aktiv, "kandidat": self.kandidat, "nicht_einsehbar": self.nicht_einsehbar, "kontexte": kontexte})
    }
}

/// Why a preview or the check before applying gives no result (15.28.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vorschaufehler {
    /// `wer` is no admin of the active state.
    NichtBefugt,
    /// No context or more than [`KONTEXTE_MAX`].
    Anzahl,
    /// The context with this index (0 based, as asked) has no valid form, or names a team that neither state has.
    KontextUngueltig(usize),
    /// A value of the candidate that [`setzen`] would refuse: the place (`firma`, `gruppe <schluessel>`, `nutzer`), the key and the
    /// code of [`setzen`].
    KandidatUngueltig {
        /// The place of the value.
        ebene: String,
        /// The key.
        schluessel: String,
        /// The code of [`setzen`], for example `ebenen.lockerung`.
        code: &'static str,
    },
    /// The active state is not the one of the preview: a new preview is needed.
    Veraltet,
    /// The candidate to apply is not the one of the preview: a new preview is needed.
    KandidatAnders,
}

impl Vorschaufehler {
    /// The fixed code of the error (15.28.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Vorschaufehler::NichtBefugt => "vorschau.nicht_befugt",
            Vorschaufehler::Anzahl => "vorschau.anzahl",
            Vorschaufehler::KontextUngueltig(_) => "vorschau.kontext_ungueltig",
            Vorschaufehler::KandidatUngueltig { .. } => "vorschau.kandidat_ungueltig",
            Vorschaufehler::Veraltet => "vorschau.veraltet",
            Vorschaufehler::KandidatAnders => "vorschau.kandidat_anders",
        }
    }

    /// The error as JSON: `{"code"}`, with `index` for a context and `ebene`, `schluessel` and `grund` for a value of the candidate.
    #[must_use]
    pub fn als_wert(&self) -> Value {
        match self {
            Vorschaufehler::KontextUngueltig(i) => json!({"code": self.code(), "index": i}),
            Vorschaufehler::KandidatUngueltig {
                ebene,
                schluessel,
                code,
            } => {
                json!({"code": self.code(), "ebene": ebene, "schluessel": schluessel, "grund": code})
            }
            _ => json!({"code": self.code()}),
        }
    }
}

/// The contexts from a JSON list (15.28.2). Errors: [`Vorschaufehler::Anzahl`] for a value that is no list, an empty list and a list
/// of more than [`KONTEXTE_MAX`]; [`Vorschaufehler::KontextUngueltig`] with the index of the first context in no valid form.
///
/// # Errors
/// As above.
pub fn kontexte_lesen(w: &Value) -> Result<Vec<Pruefkontext>, Vorschaufehler> {
    let liste = w.as_array().ok_or(Vorschaufehler::Anzahl)?;
    if liste.is_empty() || liste.len() > KONTEXTE_MAX {
        return Err(Vorschaufehler::Anzahl);
    }
    liste
        .iter()
        .enumerate()
        .map(|(i, k)| {
            Pruefkontext::aus_wert(k)
                .filter(Pruefkontext::gueltig)
                .ok_or(Vorschaufehler::KontextUngueltig(i))
        })
        .collect()
}

/// The check sum of a state: sha256 (hex, lower case) over RFC 8785 of its parts, the groups in the order of the company file. Two
/// states with the same sum give the same view for every person.
#[must_use]
pub fn pruefsumme(stand: &Stand) -> String {
    let gruppen: Vec<Value> = stand.gruppen.iter().map(|(g, m)| json!([g, m])).collect();
    let namen: Vec<Value> = stand
        .gruppennamen
        .iter()
        .map(|(g, n)| json!([g, n]))
        .collect();
    let werte = &stand.werte;
    let wert = json!({
        "klassen": stand.klassen, "admins": stand.admins, "gruppen": gruppen, "gruppennamen": namen,
        "werte": {"firma": werte.firma, "gruppen": werte.gruppen, "nutzer": werte.nutzer}
    });
    // A JSON value of serde_json holds no number that is not finite, so `kanonisch` cannot fail here.
    let text = formate::kette::kanonisch(&wert).unwrap_or_default();
    formate::kette::sha256_hex(text.as_bytes())
}

/// The name of a direction as the report carries it.
fn regel(r: Richtung) -> &'static str {
    match r {
        Richtung::Frei => "frei",
        Richtung::Schnitt => "schnitt",
        Richtung::AusStrenger => "aus_strenger",
        Richtung::NurFirma => "nur_firma",
        Richtung::Fest => "fest",
        Richtung::Vereinigung => "vereinigung",
    }
}

/// Tightens, loosens or only changes (15.28.3): the loosening test of the company level in both directions. A key for which both
/// directions loosen (a free choice, a list that both gains and loses) has no order and only changes.
fn wirkung(e: &Eintrag, vorher: &Value, nachher: &Value) -> Wirkung {
    let lockerer = katalog::lockert_firma(e, Some(vorher), Some(nachher));
    let strenger = katalog::lockert_firma(e, Some(nachher), Some(vorher));
    match (lockerer, strenger) {
        (true, false) => Wirkung::Lockerer,
        (false, true) => Wirkung::Strenger,
        _ => Wirkung::Geaendert,
    }
}

/// The state without the imagined member: it is no admin, no member of a group and has no values.
fn ohne_gast(stand: &Stand) -> Stand {
    let mut s = stand.clone();
    s.admins.retain(|a| a != GAST);
    for (_, m) in &mut s.gruppen {
        m.retain(|x| x != GAST);
    }
    s.werte.nutzer.remove(GAST);
    s
}

/// The view of a context in one state. A person gets its own view; a team gets the view of an imagined member of the group (only the
/// company and the group), and no team the view of an imagined member of no group (only the company). A team the state does not have
/// gives the view without a group.
fn sicht_fuer(stand: &Stand, k: &Pruefkontext) -> Einstellungen {
    if let Some(p) = &k.person {
        return sicht(stand, p);
    }
    let mut s = ohne_gast(stand);
    if let Some(t) = &k.team
        && let Some((_, m)) = s.gruppen.iter_mut().find(|(g, _)| g == t)
    {
        m.push(GAST.to_owned());
    }
    sicht(&s, GAST)
}

/// One value that hangs on a customer or a project: the key with the identifier, the value (`null` without one) and its origin.
type Gebunden = (String, Value, String);

/// The values of a view that hang on the customer or the project of the context (15.28.3): the labelling of the customer
/// (`optionen.ki_kennzeichnung`), the customer of the project (`kosten.kunden`) and the budget of each (`kosten.budgets`).
fn gebunden(k: &Pruefkontext, s: &Einstellungen) -> Vec<Gebunden> {
    let mut aus = Vec::new();
    let wert_von = |schluessel: &str| s.eintrag(schluessel).map(|e| e.wert.clone());
    let budget = |art: &str, kennung: &str| {
        wert_von("kosten.budgets")?
            .as_array()?
            .iter()
            .find(|b| b.get(art).and_then(Value::as_str) == Some(kennung))
            .and_then(|b| b.get("grenze").cloned())
    };
    let mut nimm = |schluessel: &str, art: &str, kennung: &str, wert: Option<Value>| {
        if let Some(e) = s.eintrag(schluessel) {
            aus.push((
                format!("{schluessel}/{art}/{kennung}"),
                wert.unwrap_or(Value::Null),
                e.herkunft.clone(),
            ));
        }
    };
    if let Some(kunde) = &k.kunde {
        nimm(
            "optionen.ki_kennzeichnung",
            "kunde",
            kunde,
            wert_von("optionen.ki_kennzeichnung").and_then(|w| w.get(kunde).cloned()),
        );
        nimm("kosten.budgets", "kunde", kunde, budget("kunde", kunde));
    }
    if let Some(projekt) = &k.projekt {
        nimm(
            "kosten.kunden",
            "projekt",
            projekt,
            wert_von("kosten.kunden").and_then(|w| w.get(projekt).cloned()),
        );
        nimm(
            "kosten.budgets",
            "projekt",
            projekt,
            budget("projekt", projekt),
        );
    }
    aus
}

/// The kind of change of a budget: a new budget or a lower limit tightens, a budget that goes or a higher limit loosens.
fn wirkung_budget(vorher: &Value, nachher: &Value) -> Wirkung {
    match (vorher.as_i64(), nachher.as_i64()) {
        (None, Some(_)) => Wirkung::Strenger,
        (Some(_), None) => Wirkung::Lockerer,
        (Some(a), Some(n)) if n < a => Wirkung::Strenger,
        (Some(a), Some(n)) if n > a => Wirkung::Lockerer,
        _ => Wirkung::Geaendert,
    }
}

/// The changed keys of one context.
fn aenderungen(
    aktiv: &Stand,
    kandidat: &Stand,
    k: &Pruefkontext,
    bereich: &Bereich,
) -> Vec<Aenderung> {
    let alt = sicht_fuer(aktiv, k);
    let neu = sicht_fuer(kandidat, k);
    let mut aus = Vec::new();
    for ((s, a), (_, n)) in alt.0.iter().zip(&neu.0) {
        // `leseklassen` names other persons; an admin of a team does not see them (15.28.4).
        if a.wert == n.wert || (*s == katalog::LESEKLASSEN && matches!(bereich, Bereich::Teams(_)))
        {
            continue;
        }
        let Some(e) = katalog::eintrag(s) else {
            continue;
        };
        aus.push(Aenderung {
            schluessel: (*s).to_owned(),
            vorher: Entscheidung {
                wert: a.wert.clone(),
                herkunft: a.herkunft.clone(),
            },
            nachher: Entscheidung {
                wert: n.wert.clone(),
                herkunft: n.herkunft.clone(),
            },
            wirkung: wirkung(e, &a.wert, &n.wert),
            regel: regel(e.richtung),
        });
    }
    for ((name, vor, vh), (_, nach, nh)) in gebunden(k, &alt).into_iter().zip(gebunden(k, &neu)) {
        if vor != nach {
            let budget = name.starts_with("kosten.budgets/");
            aus.push(Aenderung {
                wirkung: if budget {
                    wirkung_budget(&vor, &nach)
                } else {
                    Wirkung::Geaendert
                },
                schluessel: name,
                vorher: Entscheidung {
                    wert: vor,
                    herkunft: vh,
                },
                nachher: Entscheidung {
                    wert: nach,
                    herkunft: nh,
                },
                regel: "nur_firma",
            });
        }
    }
    aus
}

/// The keys of one place in the order of the check: `sitzung.harness` and `sitzung.modell` come last, because [`setzen`] checks them
/// against `harnesses` and `modelle` of the same place, so these must be there first.
fn in_pruefreihenfolge(platz: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut l: Vec<_> = platz.iter().collect();
    l.sort_by_key(|(s, _)| s.starts_with("sitzung."));
    l
}

/// Replays every value of the candidate through [`setzen`] as an admin, the company first, then the groups, then the persons, so that
/// each value meets the levels above it. The first value that [`setzen`] refuses is the error; a stored `null` is none either.
fn kandidat_pruefen(kandidat: &Stand) -> Result<(), Vorschaufehler> {
    let mut probe = Stand {
        admins: vec![PRUEFER.to_owned()],
        werte: crate::Werte::default(),
        ..kandidat.clone()
    };
    let w = &kandidat.werte;
    let mut plaetze: Vec<(String, &str, &Map<String, Value>)> =
        vec![("firma".to_owned(), PRUEFER, &w.firma)];
    // the groups of the company file first, then any group that only the values name (setzen refuses it with `ebenen.gruppe_unbekannt`)
    let bekannt = kandidat.gruppen.iter().map(|(g, _)| g);
    let genannt = w
        .gruppen
        .keys()
        .filter(|g| !kandidat.gruppen.iter().any(|(b, _)| b == *g));
    for g in bekannt.chain(genannt) {
        if let Some(platz) = w.gruppen.get(g) {
            plaetze.push((format!("gruppe {g}"), PRUEFER, platz));
        }
    }
    for (p, platz) in &w.nutzer {
        plaetze.push(("nutzer".to_owned(), p.as_str(), platz));
    }
    for (ebene, wer, platz) in plaetze {
        for (schluessel, wert) in in_pruefreihenfolge(platz) {
            let bereich = katalog::eintrag(schluessel).map_or("admin", |e| e.bereich.text());
            let code = if wert.is_null() {
                Some("ebenen.wert_ungueltig")
            } else {
                setzen(
                    &mut probe,
                    wer,
                    &json!(bereich),
                    &json!(ebene),
                    &json!(schluessel),
                    wert,
                )
                .code
                .map(crate::Code::text)
            };
            if let Some(code) = code {
                return Err(Vorschaufehler::KandidatUngueltig {
                    ebene: ebene.split(' ').next().unwrap_or_default().to_owned(),
                    schluessel: schluessel.clone(),
                    code,
                });
            }
        }
    }
    Ok(())
}

/// The preview (15.28): what changes for each context if `kandidat` replaces `aktiv`. Nothing is activated; both states stay as they
/// are.
///
/// `wer` is the pseudonym of the asker, measured by the service (15.2). `bereich` is what that admin may see; the contract names no
/// scope of an admin, so the caller derives it. Stages, the first failed one gives the error:
/// 1. `wer` is an admin of `aktiv` (never of `kandidat`): [`Vorschaufehler::NichtBefugt`];
/// 2. 1 to [`KONTEXTE_MAX`] contexts: [`Vorschaufehler::Anzahl`];
/// 3. each context has a valid form and names no team that neither state has: [`Vorschaufehler::KontextUngueltig`];
/// 4. every value of `kandidat` passes [`setzen`]: [`Vorschaufehler::KandidatUngueltig`].
///
/// # Errors
/// As the stages above.
pub fn vorschau(
    aktiv: &Stand,
    kandidat: &Stand,
    wer: &str,
    bereich: &Bereich,
    kontexte: &[Pruefkontext],
) -> Result<Vorschau, Vorschaufehler> {
    if !aktiv.ist_admin(wer) {
        return Err(Vorschaufehler::NichtBefugt);
    }
    if kontexte.is_empty() || kontexte.len() > KONTEXTE_MAX {
        return Err(Vorschaufehler::Anzahl);
    }
    let hat_team = |t: &str| {
        aktiv
            .gruppen
            .iter()
            .chain(&kandidat.gruppen)
            .any(|(g, _)| g == t)
    };
    for (i, k) in kontexte.iter().enumerate() {
        if !k.gueltig() || k.team.as_deref().is_some_and(|t| !hat_team(t)) {
            return Err(Vorschaufehler::KontextUngueltig(i));
        }
    }
    kandidat_pruefen(kandidat)?;
    let sichtbar: Vec<&Pruefkontext> = kontexte
        .iter()
        .filter(|k| bereich.sieht(aktiv, k))
        .collect();
    Ok(Vorschau {
        aktiv: pruefsumme(aktiv),
        kandidat: pruefsumme(kandidat),
        nicht_einsehbar: kontexte.len() - sichtbar.len(),
        kontexte: sichtbar
            .into_iter()
            .map(|k| Kontextbericht {
                kontext: k.clone(),
                aenderungen: aenderungen(aktiv, kandidat, k, bereich),
            })
            .collect(),
    })
}

/// The check before applying (15.28.6): the preview still holds if the active state and the candidate are the ones it was made for.
/// Otherwise a new preview is needed.
///
/// # Errors
/// [`Vorschaufehler::Veraltet`] if `aktiv` has another sum than at the preview, then [`Vorschaufehler::KandidatAnders`] if `kandidat`
/// has.
pub fn anwenden_pruefen(
    vorschau: &Vorschau,
    aktiv: &Stand,
    kandidat: &Stand,
) -> Result<(), Vorschaufehler> {
    if pruefsumme(aktiv) != vorschau.aktiv {
        return Err(Vorschaufehler::Veraltet);
    }
    if pruefsumme(kandidat) != vorschau.kandidat {
        return Err(Vorschaufehler::KandidatAnders);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

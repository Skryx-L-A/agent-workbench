//! `entscheide`: one event against the state, in the fixed order of stages (contract 6, section 4).

use std::collections::BTreeMap;

use formate::kette::{kanonisch, sha256_hex};
use serde_json::{Map, Value, json};

use crate::start::{self, Sicht};
// section 19 (addendum 18.12.2026): the class of a tool
use crate::einstellungen::Klasse;
use crate::{
    Anfrage, Anfragezustand, Antwort, Aufrufer, Code, Ende, Ereignis, Ergebnis, Offen,
    Protokollzeile, Schreibaufruf, Sitzung, Vorgang, ZEIT_MAX, Zusage, Zusatz, Zustand, form,
};

/// Largest deadline in milliseconds (contract 2: 1 to 86400000).
const FRIST_MAX: i64 = 86_400_000;

/// Largest `argumente` in RFC 8785, in bytes.
const ARGUMENTE_MAX: usize = 1_048_576;
/// Largest preview in bytes (UTF-8).
const VORSCHAU_MAX: usize = 65_536;
/// Longest proof in characters.
const NACHWEIS_MAX: usize = 4096;
/// Largest number `n` of a request identifier `mf-<laden_ms>-<n>`: the form allows at most ten digits.
pub(crate) const ANFRAGE_MAX: u64 = 9_999_999_999;
/// Largest number `n` of a promise identifier `zs-<laden_ms>-<n>` (section 15.3, stage 11).
pub(crate) const ZUSAGE_MAX: u64 = 9_999_999_999;
/// How long a promise holds (section 15.3, stage 12).
pub(crate) const ZUSAGE_FRIST_MS: i64 = 30_000;
/// The prefix under which the store keeps an identifier of `brain_mensch` (addendum `fassung2/pseudonym`, section 3). An
/// identifier of `kern` must not begin with it, so the two ways never meet the same person.
pub(crate) const VORSILBE_MENSCH: &str = "bm-";
/// The longest identifier of `brain_mensch`: with the prefix it fits the 64 characters of contract 9.
const MENSCH_KENNUNG_MAX: usize = 61;
/// Prefixes an identifier of `brain_mensch` must not begin with: a pseudonym, a folder mark, a session of a human.
const MENSCH_VERBOTEN: [&str; 3] = ["ps_", "ft_", "eh_"];
/// At most this many requests `person.pseudonym` of `brain_mensch` per window (addendum `fassung2/pseudonym`, section 4);
/// fixed, no setting.
pub(crate) const PSEUDONYM_GRENZE: u32 = 64;
/// The length of a window of the flood limit (version 2, section 6.2, `flut.fenster_ms`): its default, as long as the
/// settings of version 2 carry no such value.
pub(crate) const PSEUDONYM_FENSTER_MS: i64 = 60_000;
/// The server of the brain: the only one of `brain_mensch` (version 2, section 4.4).
pub(crate) const SERVER_BRAIN: &str = "brain";
/// At most this many nonces of `brain_mensch` at the same time; then `mcp.anfragen` of `brain_mensch` is refused with
/// `stelle.anfragen_erschoepft` (fail closed). A nonce is forgotten only after its `bis_ms` (addendum 17.12.2026, M3), when
/// the window refuses its proof anyway; with [`HANDELN_GRENZE`] the cap is not reached.
pub(crate) const NONCES_MAX: usize = 262_144;
/// At most this many valid `mcp.anfragen` of `brain_mensch` per window of [`PSEUDONYM_FENSTER_MS`] (addendum 17.12.2026, M3);
/// fixed, no setting. As many as `person.pseudonym`: one human at one service, and every request is one write to the brain.
pub(crate) const HANDELN_GRENZE: u32 = 64;
/// An ended request (refused, run out, redeemed) stays this long after its deadline `bis`, for `mcp.stand` and
/// `mcp.einloesen`; then stage 1 drops it and both answer `stelle.anfrage_unbekannt` (addendum 17.12.2026, M3).
pub(crate) const ENDE_HALTEN_MS: i64 = 3_600_000;
/// At most this many running requests (`offen`, `erteilt`) per session; requests without a session count together like one
/// session (version 2, section 6.1, `flut.offene_je_sitzung`): its default, as long as the settings of version 2 carry no such
/// value (addendum 17.12.2026).
pub(crate) const OFFENE_JE_SITZUNG: usize = 16;

type Pruefung = fn(&Value) -> bool;

fn ist_kennung(v: &Value) -> bool {
    v.as_str().is_some_and(form::kennung)
}

fn ist_werkzeug(v: &Value) -> bool {
    v.as_str().is_some_and(form::werkzeug)
}

fn ist_anfrage(v: &Value) -> bool {
    v.as_str().is_some_and(form::anfrage)
}

fn ist_modell(v: &Value) -> bool {
    v.as_str().is_some_and(form::modell)
}

fn ist_kunde(v: &Value) -> bool {
    v.is_null() || ist_kennung(v)
}

fn ist_pseudonym(v: &Value) -> bool {
    v.as_str().is_some_and(form::pseudonym)
}

fn ist_argumente(v: &Value) -> bool {
    v.is_object() && kanonisch(v).is_ok_and(|t| t.len() <= ARGUMENTE_MAX)
}

fn ist_vorschau(v: &Value) -> bool {
    v.is_null() || v.as_str().is_some_and(|t| t.len() <= VORSCHAU_MAX)
}

fn ist_frist(v: &Value) -> bool {
    form::ganzzahl_in(v, 1, FRIST_MAX)
}

fn ist_entscheidung(v: &Value) -> bool {
    matches!(v.as_str(), Some("erteilen" | "ablehnen"))
}

fn ist_sha256(v: &Value) -> bool {
    v.as_str().is_some_and(|t| form::hex(t, 64))
}

fn ist_nachweis(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|t| (1..=NACHWEIS_MAX).contains(&t.chars().count()))
}

const ANFRAGEN: [(&str, Pruefung); 7] = [
    ("argumente", ist_argumente),
    ("frist_ms", ist_frist),
    ("person", ist_pseudonym),
    ("server", ist_kennung),
    ("sitzung", ist_kennung),
    ("vorschau", ist_vorschau),
    ("werkzeug", ist_werkzeug),
];
/// The input of `mcp.anfragen` of `brain_mensch` (version 2, section 4): the fields of version 1 with `sitzung` also `null`,
/// optionally `zweite_person`, and `nachweis` and `nonce` together or not at all (a missing proof is refused in stage 4).
fn anfragen_mensch_eingabe(eingabe: &Value) -> bool {
    const PFLICHT: [(&str, Pruefung); 6] = [
        ("argumente", ist_argumente),
        ("frist_ms", ist_frist),
        ("person", ist_pseudonym),
        ("server", ist_kennung),
        ("vorschau", ist_vorschau),
        ("werkzeug", ist_werkzeug),
    ];
    const WAHL: [(&str, Pruefung); 4] = [
        ("zweite_person", Value::is_boolean),
        ("nachweis", ist_nachweis),
        ("nonce", ist_nonce),
        ("bis_ms", ist_zeit),
    ];
    let Some(o) = eingabe.as_object() else {
        return false;
    };
    let sitzung = o
        .get("sitzung")
        .is_some_and(|v| v.is_null() || ist_kennung(v));
    let pflicht = PFLICHT.iter().all(|(k, p)| o.get(*k).is_some_and(p));
    let wahl = WAHL.iter().all(|(k, p)| o.get(*k).is_none_or(p));
    let bekannt = o.keys().all(|k| {
        k == "sitzung" || PFLICHT.iter().any(|(n, _)| n == k) || WAHL.iter().any(|(n, _)| n == k)
    });
    // `nachweis`, `nonce` and `bis_ms` come together or not at all (addendum 17.12.2026)
    let zusammen = o.contains_key("nachweis") == o.contains_key("nonce")
        && o.contains_key("nachweis") == o.contains_key("bis_ms");
    sitzung && pflicht && wahl && bekannt && zusammen
}

/// A time in ms from 0 to [`ZEIT_MAX`].
fn ist_zeit(v: &Value) -> bool {
    v.as_i64().is_some_and(|t| (0..=ZEIT_MAX).contains(&t))
}

/// A nonce: `^[0-9a-f]{32}$` (version 2, section 4, forms of stage 3).
fn ist_nonce(v: &Value) -> bool {
    v.as_str().is_some_and(|t| form::hex(t, 32))
}

/// The fields of version 2 for a request of `brain_mensch`, `None` for any other kind (the answers of version 1 stay as
/// they are).
fn zusatz(a: &Anfrage) -> Option<Zusatz> {
    (a.art == Aufrufer::BrainMensch).then(|| Zusatz {
        entscheidend: a.entscheidend.clone(),
        mitentscheidend: None,
        werkzeug: a.werkzeug.clone(),
        zweite_person: a.zweite_person,
    })
}

const ENTSCHEIDEN: [(&str, Pruefung); 3] = [
    ("anfrage", ist_anfrage),
    ("entscheidung", ist_entscheidung),
    ("nachweis", ist_nachweis),
];
const ABNEHMEN: [(&str, Pruefung); 2] = [("inhalt", ist_sha256), ("nachweis", ist_nachweis)];
const EINLOESEN: [(&str, Pruefung); 4] = [
    ("anfrage", ist_anfrage),
    ("argumente", ist_argumente),
    ("server", ist_kennung),
    ("werkzeug", ist_werkzeug),
];
const STAND: [(&str, Pruefung); 1] = [("anfrage", ist_anfrage)];
const PSEUDONYM: [(&str, Pruefung); 1] = [("kennung", ist_kennung)];
const WORKER: [(&str, Pruefung); 8] = [
    ("effort", ist_kennung),
    ("harness", ist_kennung),
    ("kunde", ist_kunde),
    ("laufend", ist_laufend),
    ("modell", ist_modell),
    ("rolle", ist_kennung),
    ("route", ist_kennung),
    ("sitzung", ist_kennung),
];

fn ist_laufend(v: &Value) -> bool {
    form::ganzzahl_in(v, 0, crate::worker::LAUFEND_MAX)
}

/// The input of `person.pseudonym` (addendum `fassung2/pseudonym`, section 2, stage 3): exactly the field `kennung`. For
/// `brain_mensch` `^[a-z0-9][a-z0-9._-]{0,60}$` without the prefixes `ps_`, `ft_` and `eh_`; for `kern` the identifier of
/// contract 9 that does not begin with `bm-`.
fn pseudonym_eingabe(aufrufer: Aufrufer, eingabe: &Value) -> bool {
    if !felder(eingabe, &PSEUDONYM) {
        return false;
    }
    let kennung = feld(eingabe, "kennung");
    if aufrufer == Aufrufer::BrainMensch {
        let verboten = MENSCH_VERBOTEN.iter().any(|v| kennung.starts_with(v));
        kennung.len() <= MENSCH_KENNUNG_MAX && !verboten
    } else {
        !kennung.starts_with(VORSILBE_MENSCH)
    }
}

/// The input is an object with exactly these fields, each with its form.
fn felder(eingabe: &Value, pruefungen: &[(&str, Pruefung)]) -> bool {
    eingabe.as_object().is_some_and(|o| {
        o.len() == pruefungen.len()
            && pruefungen
                .iter()
                .all(|(k, pruefe)| o.get(*k).is_some_and(pruefe))
    })
}

/// The input of `sitzung.starten`: `{"start": {"text": …}}` or `{"start": {"b64": …}}`, with `orchestrator` and `zusage` as
/// optional fields of the operation (section 15.2) and `konto` with `konto_id` (stage 16b). `zusage` without `orchestrator`
/// is no valid input, nor `konto` without `konto_id` or the other way round.
struct Starteingabe {
    bytes: Vec<u8>,
    orchestrator: Option<String>,
    zusage: Option<String>,
    konto: Option<crate::routenfreigaben::Konto>,
}

fn starteingabe(eingabe: &Value) -> Option<Starteingabe> {
    let o = eingabe.as_object()?;
    if o.keys().any(|k| {
        !matches!(
            k.as_str(),
            "start" | "orchestrator" | "zusage" | "konto" | "konto_id"
        )
    }) {
        return None;
    }
    let text = |k: &str, gilt: fn(&str) -> bool| match o.get(k) {
        None => Some(None),
        Some(v) => v.as_str().filter(|t| gilt(t)).map(|t| Some(t.to_owned())),
    };
    let orchestrator = text("orchestrator", form::kennung)?;
    let zusage = text("zusage", form::zusage)?;
    if zusage.is_some() && orchestrator.is_none() {
        return None;
    }
    let konto = match (
        text("konto", regelebenen::vorgabe::ist_konto)?,
        text("konto_id", crate::routenfreigaben::ist_konto_id)?,
    ) {
        (None, None) => None,
        (Some(name), Some(id)) => Some(crate::routenfreigaben::Konto { name, id }),
        _ => return None,
    };
    let start = o.get("start")?.as_object().filter(|s| s.len() == 1)?;
    let bytes = match start.iter().next()? {
        (k, Value::String(t)) if k == "text" => Some(t.clone().into_bytes()),
        (k, Value::String(t)) if k == "b64" => form::base64(t),
        _ => None,
    }?;
    Some(Starteingabe {
        bytes,
        orchestrator,
        zusage,
        konto,
    })
}

/// The text of a field of a checked input.
fn feld<'a>(eingabe: &'a Value, schluessel: &str) -> &'a str {
    eingabe
        .get(schluessel)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// sha256 over RFC 8785 of `{"argumente", "server", "werkzeug"}` (section 6).
fn digest(eingabe: &Value) -> String {
    let wert = json!({
        "argumente": eingabe.get("argumente"),
        "server": feld(eingabe, "server"),
        "werkzeug": feld(eingabe, "werkzeug"),
    });
    sha256_hex(kanonisch(&wert).unwrap_or_default().as_bytes())
}

/// The challenge of the human (section 6) as bytes.
fn herausforderung(kennung: &str, a: &Anfrage, entscheidung: &str) -> Vec<u8> {
    crate::pruefer::herausforderung(
        kennung,
        &a.digest,
        entscheidung,
        a.vorschau_sha256.as_deref(),
    )
}

/// The line `mcp.schreibaufruf` for the end of a request.
fn endzeile(kennung: String, a: &Anfrage, ergebnis: Ende) -> Protokollzeile {
    Protokollzeile::Schreibaufruf(Schreibaufruf {
        anfrage: kennung,
        digest: a.digest.clone(),
        entscheidend: a.entscheidend.clone(),
        ergebnis,
        person: a.person.clone(),
        server: a.server.clone(),
        sitzung: a.sitzung.clone(),
        werkzeug: a.werkzeug.clone(),
        zeit_anfrage_ms: a.angefragt_ms,
        zeit_entscheidung_ms: a.entschieden_ms,
    })
}

/// The way back of one event (addendum 17.12.2026, M3): the counters before it and the old value of every entry it
/// touched, in order. [`Rueckweg::zuruecknehmen`] gives the state before the event again; the shell uses it when the lines
/// cannot be written (section 13.1). It replaces the copy of the whole state per event.
#[derive(Debug, Default)]
pub struct Rueckweg {
    zeit_max: i64,
    zaehler: u64,
    zusage_zaehler: u64,
    pseudonym_fenster: (i64, u32),
    handeln_fenster: (i64, u32),
    anfragen: Vec<(u64, Option<Anfrage>)>,
    sitzungen: Vec<(String, Option<Sitzung>)>,
    zusagen: Vec<(u64, Option<Zusage>)>,
    nonces: Vec<(String, Option<i64>)>,
    antrag_zaehler: u64,
    antraege: Vec<(u64, Option<crate::einsicht::Antrag>)>,
    pflicht_antraege: Vec<(u64, Option<crate::pflicht::PflichtAntrag>)>,
    /// The rule file before the event, once the event changed it (only an existing file changes).
    regeldatei: Option<crate::Regeldatei>,
    zugang_zaehler: u64,
    zugaenge: Vec<(u64, Option<crate::hersteller::Zugang>)>,
}

/// Puts back the old values of one map, the last change first.
fn zurueck<K: Ord, V>(karte: &mut BTreeMap<K, V>, alt: Vec<(K, Option<V>)>) {
    for (k, v) in alt.into_iter().rev() {
        match v {
            Some(v) => {
                karte.insert(k, v);
            }
            None => {
                karte.remove(&k);
            }
        }
    }
}

impl Rueckweg {
    fn neu(z: &Zustand) -> Self {
        Self {
            zeit_max: z.zeit_max,
            zaehler: z.zaehler,
            zusage_zaehler: z.zusage_zaehler,
            pseudonym_fenster: z.pseudonym_fenster,
            handeln_fenster: z.handeln_fenster,
            antrag_zaehler: z.antrag_zaehler,
            zugang_zaehler: z.zugang_zaehler,
            ..Self::default()
        }
    }

    /// Gives `z` the state from before the event of this way back. `z` must be the state the event changed, with no other
    /// event in between.
    pub fn zuruecknehmen(self, z: &mut Zustand) {
        z.zeit_max = self.zeit_max;
        z.zaehler = self.zaehler;
        z.zusage_zaehler = self.zusage_zaehler;
        z.pseudonym_fenster = self.pseudonym_fenster;
        z.handeln_fenster = self.handeln_fenster;
        zurueck(&mut z.anfragen, self.anfragen);
        zurueck(&mut z.sitzungen, self.sitzungen);
        zurueck(&mut z.zusagen, self.zusagen);
        zurueck(&mut z.nonces, self.nonces);
        z.antrag_zaehler = self.antrag_zaehler;
        zurueck(&mut z.antraege, self.antraege);
        zurueck(&mut z.pflicht_antraege, self.pflicht_antraege);
        if let Some(datei) = self.regeldatei {
            z.regeldatei = Some(datei);
        }
        z.zugang_zaehler = self.zugang_zaehler;
        zurueck(&mut z.zugaenge, self.zugaenge);
    }
}

/// One event decided in place (addendum 17.12.2026, M3): the answer, the lines, the effective time and the way back.
#[derive(Debug)]
pub struct Schritt {
    /// The answer.
    pub antwort: Antwort,
    /// The lines of the event in their order (section 7.4).
    pub zeilen: Vec<Protokollzeile>,
    /// The effective time, as in [`Ergebnis`].
    pub zeit_ms: i64,
    /// The way back to the state before the event.
    pub rueckweg: Rueckweg,
    /// The new rule file after an effective change of a duty, as in [`Ergebnis`].
    pub datei: Option<String>,
}

impl Schritt {
    /// The lines of the event as one sequence of texts after `vorher` (see [`crate::verketten`]).
    ///
    /// # Errors
    /// `zeit_ungueltig` when a time lies outside of 1970 up to 9999.
    pub fn zeilen_texte(&self, vorher: &str) -> Result<Vec<String>, formate::kette::Fehler> {
        crate::verketten(&self.zeilen, vorher, self.zeit_ms)
    }
}

/// One event in work: the state it changes in place, its way back, the effective time and the lines so far.
struct Lauf<'a> {
    z: &'a mut Zustand,
    rueck: Rueckweg,
    jetzt: i64,
    zeilen: Vec<Protokollzeile>,
    ereignis: &'a Ereignis,
    /// The account name the shell measured for the kind `konsole` (version 2, section 4.6); it only keys the store of
    /// contract 9 and never goes into a line or an answer.
    konto: Option<&'a str>,
    /// The new rule file of an effective change of a duty (version 2, section 4.5).
    datei: Option<String>,
}

impl Lauf<'_> {
    fn fertig(self, antwort: Antwort) -> Schritt {
        Schritt {
            antwort,
            zeilen: self.zeilen,
            zeit_ms: self.jetzt,
            rueckweg: self.rueck,
            datei: self.datei,
        }
    }

    /// Notes the old value of request `n` before a change.
    fn merke_anfrage(&mut self, n: u64) {
        let alt = self.z.anfragen.get(&n).cloned();
        self.rueck.anfragen.push((n, alt));
    }

    /// Notes the old value of session `k` before a change.
    fn merke_sitzung(&mut self, k: &str) {
        let alt = self.z.sitzungen.get(k).cloned();
        self.rueck.sitzungen.push((k.to_owned(), alt));
    }

    /// Notes the old value of promise `n` before a change.
    fn merke_zusage(&mut self, n: u64) {
        let alt = self.z.zusagen.get(&n).cloned();
        self.rueck.zusagen.push((n, alt));
    }

    /// Notes the old value of nonce `k` before a change.
    fn merke_nonce(&mut self, k: &str) {
        let alt = self.z.nonces.get(k).copied();
        self.rueck.nonces.push((k.to_owned(), alt));
    }

    /// Notes the old value of the request of a look `n` before a change (version 2, section 4.6).
    fn merke_antrag(&mut self, n: u64) {
        let alt = self.z.antraege.get(&n).cloned();
        self.rueck.antraege.push((n, alt));
    }

    /// A refusal with its line (sections 7.2 and 7.3).
    fn nein(mut self, code: Code, sicht: Sicht) -> Schritt {
        let vorgang = &self.ereignis.vorgang;
        let zeile = if let Vorgang::SitzungStarten(_) = vorgang {
            Protokollzeile::SitzungAbgelehnt(code, sicht)
        } else {
            Protokollzeile::VorgangAbgelehnt {
                // version 2, section 7: any identifier `mf-` or `an-` of the input, in this order
                anfrage: [
                    ("anfrage", form::anfrage as fn(&str) -> bool),
                    ("antrag", form::antrag),
                    ("zugang", form::zugang),
                ]
                .iter()
                .find_map(|(k, gilt)| {
                    vorgang
                        .eingabe()
                        .get(*k)
                        .and_then(Value::as_str)
                        .filter(|t| gilt(t))
                })
                .map(str::to_owned),
                aufrufer: self.ereignis.aufrufer,
                grund: code,
                vorgang: vorgang.name(),
            }
        };
        self.zeilen.push(zeile);
        self.fertig(Antwort::Nein(code))
    }

    /// Stage 1: every open or released request whose deadline has come runs out, by number.
    /// An ended request is dropped one [`ENDE_HALTEN_MS`] after its deadline (addendum 17.12.2026, M3), without a line: its
    /// line stands already.
    fn fristen(&mut self) -> u64 {
        let jetzt = self.jetzt;
        let laufend =
            |a: &Anfrage| matches!(a.zustand, Anfragezustand::Offen | Anfragezustand::Erteilt);
        let faellig: Vec<u64> = self
            .z
            .anfragen
            .iter()
            .filter(|(_, a)| laufend(a) && jetzt >= a.bis)
            .map(|(n, _)| *n)
            .collect();
        for &n in &faellig {
            self.merke_anfrage(n);
            let kennung = self.z.kennung(n);
            if let Some(a) = self.z.anfragen.get_mut(&n) {
                a.zustand = Anfragezustand::Abgelaufen;
                a.vorschau = None;
                self.zeilen.push(endzeile(kennung, a, Ende::Abgelaufen));
            }
        }
        let vorbei: Vec<u64> = self
            .z
            .anfragen
            .iter()
            .filter(|(_, a)| !laufend(a) && jetzt >= a.bis.saturating_add(ENDE_HALTEN_MS))
            .map(|(n, _)| *n)
            .collect();
        for n in vorbei {
            self.merke_anfrage(n);
            self.z.anfragen.remove(&n);
        }
        // version 2, sections 4.5 and 4.6: the requests of a look and of a duty run out in the same stage, then the accesses
        let antraege = self.antraege_fristen();
        let zugaenge = self.zugaenge_fristen();
        // section 15.3: a promise holds while the time is below its end; an expired one goes without a line
        let aus: Vec<u64> = self
            .z
            .zusagen
            .iter()
            .filter(|(_, z)| jetzt >= z.bis)
            .map(|(n, _)| *n)
            .collect();
        for n in aus {
            self.merke_zusage(n);
            self.z.zusagen.remove(&n);
        }
        u64::try_from(faellig.len())
            .unwrap_or(u64::MAX)
            .saturating_add(antraege)
            .saturating_add(zugaenge)
    }

    /// The clock drops every nonce whose `bis_ms` has come (addendum 17.12.2026, M3): the window refuses its proof from then
    /// on, so the nonce need not be kept.
    fn nonces_aufraeumen(&mut self) {
        let jetzt = self.jetzt;
        let alt: Vec<String> = self
            .z
            .nonces
            .iter()
            .filter(|(_, bis)| **bis <= jetzt)
            .map(|(k, _)| k.clone())
            .collect();
        for k in alt {
            self.merke_nonce(&k);
            self.z.nonces.remove(&k);
        }
    }

    /// The limit of `mcp.anfragen` of `brain_mensch` (addendum 17.12.2026, M3): `true` while the window holds fewer than
    /// [`HANDELN_GRENZE`] valid requests, and then the request counts; a new window counts from zero.
    fn handeln_zaehlen(&mut self) -> bool {
        let fenster = (self.jetzt - self.z.laden_ms) / PSEUDONYM_FENSTER_MS;
        let (alt, zahl) = self.z.handeln_fenster;
        let zahl = if alt == fenster { zahl } else { 0 };
        if zahl >= HANDELN_GRENZE {
            return false;
        }
        self.z.handeln_fenster = (fenster, zahl + 1);
        true
    }

    /// The number n of a promise identifier of this state that is still held, or `None`.
    fn zusage_nummer(&self, kennung: &str) -> Option<u64> {
        let n: u64 = kennung.rsplit('-').next()?.parse().ok()?;
        (self.z.zusage_kennung(n) == kennung && self.z.zusagen.contains_key(&n)).then_some(n)
    }

    /// The number n of a request identifier of this state, or `None`.
    fn nummer(&self, kennung: &str) -> Option<u64> {
        let n: u64 = kennung.rsplit('-').next()?.parse().ok()?;
        (self.z.kennung(n) == kennung && self.z.anfragen.contains_key(&n)).then_some(n)
    }

    fn starten(mut self, eingabe: &Value) -> Schritt {
        let Some(eingabe) = starteingabe(eingabe) else {
            return self.nein(Code::EingabeUngueltig, Sicht::default());
        };
        // stage 16a with the entries of the level `firma` the shell read (section 4, "Stufe 16a an der Stelle"), never with
        // entries of the input
        let start = match start::pruefen_mit(
            &eingabe.bytes,
            start::Form::Datei,
            &self.z.einstellungen,
            self.z.modellklassen.as_deref().map_err(|_| ()),
        ) {
            Ok(start) => start,
            Err(abgelehnt) => return self.nein(abgelehnt.code, *abgelehnt.sicht),
        };
        let sicht = Sicht {
            harness: Some(start.harness.clone()),
            kunde: start.kunde.clone(),
            route: Some(start.route.clone()),
            sitzung: start.sitzung.clone(),
        };
        let sitzung = start.sitzung.clone().unwrap_or_default();
        if self.z.sitzungen.contains_key(&sitzung) {
            return self.nein(Code::SitzungVergeben, sicht);
        }
        // stage 16b (section 4, "Stufe 16b an der Stelle"): a worker runs for the account of its orchestrator; a start of a
        // worker without an account takes it, another account does not match the promise (section 15.2, stage 4, point 2)
        let des_orchestrators = eingabe
            .orchestrator
            .as_deref()
            .and_then(|o| self.z.sitzungen.get(o))
            .map(|o| o.konto.clone());
        let konto = match des_orchestrators {
            Some(k) if eingabe.konto.is_none() => k,
            Some(k) if k != eingabe.konto => return self.nein(Code::ZusageUngueltig, sicht),
            _ => eingabe.konto.clone(),
        };
        if !crate::routenfreigaben::darf(
            &self.z.routenfreigaben,
            &start.route,
            konto.as_ref(),
            self.jetzt,
        ) {
            return self.nein(Code::ROUTE_NICHT_FREIGEGEBEN, sicht);
        }
        // section 15.2, stage 4: a worker starts only with a held promise of its orchestrator whose values the start matches
        // exactly; the start uses it up, a refusal does not
        if let Some(orchestrator) = &eingabe.orchestrator {
            let n = eingabe
                .zusage
                .as_deref()
                .and_then(|k| self.zusage_nummer(k))
                .filter(|n| {
                    self.z
                        .zusagen
                        .get(n)
                        .is_some_and(|z| z.bindet(orchestrator, &start))
                });
            let Some(n) = n else {
                return self.nein(Code::ZusageUngueltig, sicht);
            };
            self.merke_zusage(n);
            self.z.zusagen.remove(&n);
        }
        self.merke_sitzung(&sitzung);
        self.z.sitzungen.insert(
            sitzung.clone(),
            Sitzung {
                route: start.route.clone(),
                kunde: start.kunde,
                harness: start.harness,
                orchestrator: eingabe.orchestrator,
                konto,
            },
        );
        self.zeilen.push(Protokollzeile::SitzungGestartet(sicht));
        self.fertig(Antwort::Gestartet {
            sitzung,
            route: start.route,
            route_art: start.route_art,
        })
    }

    fn anfragen(mut self, eingabe: &Value) -> Schritt {
        // stage 4.0 of version 2 (section 4.4, addendum 17.12.2026 of section 14.1, point 3b): the server `brain` is only for
        // `brain_mensch` (and later `brain`), never for the hub
        if feld(eingabe, "server") == SERVER_BRAIN {
            return self.nein(Code::SERVER_NICHT_ERLAUBT, Sicht::default());
        }
        let Some(server) = self
            .z
            .einstellungen
            .mcp
            .get(feld(eingabe, "server"))
            .cloned()
        else {
            return self.nein(Code::ServerUnbekannt, Sicht::default());
        };
        // section 21: without the release of its inventory no call of the hub reaches the server, of any class
        if !server.inventar_freigegeben {
            return self.nein(Code::INVENTAR_FEHLT, Sicht::default());
        }
        // section 19.2: a server past its review date is locked for every class, also `lesen`
        if server.gesperrt(self.jetzt) {
            return self.nein(Code::PRUEFDATUM_ABGELAUFEN, Sicht::default());
        }
        if !self.z.sitzungen.contains_key(feld(eingabe, "sitzung")) {
            return self.nein(Code::SitzungUnbekannt, Sicht::default());
        }
        let werkzeug = feld(eingabe, "werkzeug");
        // section 19.1: the class comes from the settings only; a name without a class is `unumkehrbar`
        let klasse = server.klasse(werkzeug);
        if klasse == Klasse::Lesen {
            return self.fertig(Antwort::Lesend);
        }
        // Every way below takes the next identifier; past ANFRAGE_MAX it would leave its own form (contract 6, section 4).
        if self.z.zaehler >= ANFRAGE_MAX {
            return self.nein(Code::AnfragenErschoepft, Sicht::default());
        }
        let vorschau = eingabe
            .get("vorschau")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let frist = eingabe
            .get("frist_ms")
            .and_then(Value::as_i64)
            .unwrap_or_default();
        let anfrage = Anfrage {
            art: self.ereignis.aufrufer,
            server: feld(eingabe, "server").to_owned(),
            werkzeug: werkzeug.to_owned(),
            sitzung: Some(feld(eingabe, "sitzung").to_owned()),
            zweite_person: false,
            person: feld(eingabe, "person").to_owned(),
            digest: digest(eingabe),
            vorschau_sha256: vorschau.as_deref().map(|t| sha256_hex(t.as_bytes())),
            vorschau,
            angefragt_ms: self.jetzt,
            entscheidend: None,
            entschieden_ms: None,
            zustand: Anfragezustand::Offen,
            bis: self.jetzt + frist,
            einloesefrist_ms: server.einloesefrist_ms,
        };
        // section 19.1: `umkehrbar` runs without a human. Section 21: `unumkehrbar` always waits for a human; the option
        // `freigabe` no longer switches that off (no auto-approve)
        if klasse == Klasse::Umkehrbar {
            self.z.zaehler += 1;
            let kennung = self.z.kennung(self.z.zaehler);
            self.zeilen
                .push(endzeile(kennung.clone(), &anfrage, Ende::OhneFreigabe));
            return self.fertig(Antwort::OhneFreigabe {
                anfrage: kennung,
                digest: anfrage.digest,
                zusatz: None,
            });
        }
        if self.zu_viele_offen(anfrage.sitzung.as_deref()) {
            return self.nein(Code::ZU_VIELE_OFFEN, Sicht::default());
        }
        if frist > server.frist_ms {
            return self.nein(Code::FristUngueltig, Sicht::default());
        }
        self.offen_anlegen(anfrage)
    }

    /// Version 2, section 6.1 (addendum 17.12.2026): the session (or the group of requests without one) already has
    /// [`OFFENE_JE_SITZUNG`] running requests. The stage stands after `ohne_freigabe` and before `stelle.frist_ungueltig`.
    fn zu_viele_offen(&self, sitzung: Option<&str>) -> bool {
        let laufend = self
            .z
            .anfragen
            .values()
            .filter(|a| {
                a.sitzung.as_deref() == sitzung
                    && matches!(a.zustand, Anfragezustand::Offen | Anfragezustand::Erteilt)
            })
            .count();
        laufend >= OFFENE_JE_SITZUNG
    }

    /// A new open request: the next number, the answer `offen`.
    fn offen_anlegen(mut self, anfrage: Anfrage) -> Schritt {
        self.z.zaehler += 1;
        let n = self.z.zaehler;
        let antwort = Antwort::Offen {
            anfrage: self.z.kennung(n),
            digest: anfrage.digest.clone(),
            frist_bis_ms: anfrage.bis,
            vorschau_sha256: anfrage.vorschau_sha256.clone(),
            zusatz: zusatz(&anfrage),
        };
        self.merke_anfrage(n);
        self.z.anfragen.insert(n, anfrage);
        self.fertig(antwort)
    }

    /// The proof `mcp.handeln` of the frame holds (version 2, section 5, addendum 17.12.2026, N1): `bis_ms` after now, at
    /// most the window ahead, and more than the window after the load and after the last line of the chain at the start; a
    /// proof made before this load never holds, though the nonces of the last load are gone, also when the clock went back
    /// over the restart. Then the checker of `brain_mensch` over the challenge, with the pseudonym of `person`.
    fn nachweis_handeln_gilt(&self, eingabe: &Value, digest: &str, bis: Option<i64>) -> bool {
        let boden = self.z.laden_ms.max(self.z.kette_ms);
        let fenster = bis.is_some_and(|b| {
            b > self.jetzt
                && b <= self.jetzt.saturating_add(crate::HANDELN_FENSTER_MS)
                && b > boden.saturating_add(crate::HANDELN_FENSTER_MS)
        });
        let bytes = crate::herausforderung_handeln(eingabe, digest);
        fenster
            && eingabe.get("nachweis").is_some()
            && self.z.pruefer_bm.as_ref().is_some_and(|p| {
                p.pruefe(&bytes, feld(eingabe, "nachweis"))
                    .is_ok_and(|p| p == feld(eingabe, "person"))
            })
    }

    /// `mcp.anfragen` of `brain_mensch`, stage 4 (version 2, sections 4.3 and 4.4, model `fassung2/bau-faelle.mjs`): 4.0 the
    /// server is `brain`; the server is known; a session, if named, is started; a reading tool reads; then the proof over
    /// exactly this call with the pseudonym of `person`, and the nonce only once. The human acts herself: without the duty of
    /// a second person the call goes without a release, with herself as `entscheidend`; with the field `zweite_person: true`
    /// the request waits for another person.
    fn anfragen_mensch(mut self, eingabe: &Value) -> Schritt {
        let server_name = feld(eingabe, "server");
        if server_name != SERVER_BRAIN {
            return self.nein(Code::SERVER_NICHT_ERLAUBT, Sicht::default());
        }
        let Some(server) = self.z.einstellungen.mcp.get(server_name).cloned() else {
            return self.nein(Code::ServerUnbekannt, Sicht::default());
        };
        let sitzung = eingabe
            .get("sitzung")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let zweite = eingabe.get("zweite_person") == Some(&Value::Bool(true));
        // addendum 17.12.2026 of section 14.1, point 3b: a waiting request without a session is refused for now, since the
        // bridge reads `mcp.offene` only with a session
        if zweite && sitzung.is_none() {
            return self.nein(Code::EingabeUngueltig, Sicht::default());
        }
        // the proof comes before the session and before `lesend`: without the key nothing about either leaks
        let werkzeug = feld(eingabe, "werkzeug");
        let digest = digest(eingabe);
        let person = feld(eingabe, "person");
        let nonce = feld(eingabe, "nonce");
        let bis = eingabe.get("bis_ms").and_then(Value::as_i64);
        if !self.nachweis_handeln_gilt(eingabe, &digest, bis) {
            return self.nein(Code::NachweisUngueltig, Sicht::default());
        }
        if self.z.nonces.contains_key(nonce) {
            return self.nein(Code::NONCE_BENUTZT, Sicht::default());
        }
        if self.z.nonces.len() >= NONCES_MAX || self.z.zaehler >= ANFRAGE_MAX {
            return self.nein(Code::AnfragenErschoepft, Sicht::default());
        }
        // addendum 17.12.2026 (M3): at most HANDELN_GRENZE valid requests per window; a refused one uses no nonce
        if !self.handeln_zaehlen() {
            return self.nein(Code::HANDELN_GRENZE, Sicht::default());
        }
        self.merke_nonce(nonce);
        self.z
            .nonces
            .insert(nonce.to_owned(), bis.unwrap_or_default());
        if sitzung
            .as_ref()
            .is_some_and(|s| !self.z.sitzungen.contains_key(s))
        {
            return self.nein(Code::SitzungUnbekannt, Sicht::default());
        }
        if server.lesen.contains(werkzeug) {
            return self.fertig(Antwort::Lesend);
        }
        // version 2, section 4.3: the duty `senken_zweite_person` of the rule file switches the second person on for the tools of
        // the list `zweite_person` of the server; the field can only switch it on, never off
        let pflicht = self.z.regeldatei.as_ref().is_some_and(|d| {
            d.pflicht("senken_zweite_person") == Some(true)
                && d.zweite_person(server_name).iter().any(|w| w == werkzeug)
        });
        if pflicht && sitzung.is_none() {
            return self.nein(Code::EingabeUngueltig, Sicht::default());
        }
        let zweite = zweite || pflicht;
        let vorschau = eingabe
            .get("vorschau")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let frist = eingabe
            .get("frist_ms")
            .and_then(Value::as_i64)
            .unwrap_or_default();
        let mut anfrage = Anfrage {
            art: Aufrufer::BrainMensch,
            server: server_name.to_owned(),
            werkzeug: werkzeug.to_owned(),
            sitzung,
            zweite_person: zweite,
            person: person.to_owned(),
            digest,
            vorschau_sha256: vorschau.as_deref().map(|t| sha256_hex(t.as_bytes())),
            vorschau,
            angefragt_ms: self.jetzt,
            entscheidend: None,
            entschieden_ms: None,
            zustand: Anfragezustand::Offen,
            bis: self.jetzt + frist,
            einloesefrist_ms: server.einloesefrist_ms,
        };
        if !zweite {
            anfrage.entscheidend = Some(person.to_owned());
            anfrage.entschieden_ms = Some(self.jetzt);
            self.z.zaehler += 1;
            let kennung = self.z.kennung(self.z.zaehler);
            self.zeilen
                .push(endzeile(kennung.clone(), &anfrage, Ende::OhneFreigabe));
            return self.fertig(Antwort::OhneFreigabe {
                anfrage: kennung,
                zusatz: zusatz(&anfrage),
                digest: anfrage.digest,
            });
        }
        if self.zu_viele_offen(anfrage.sitzung.as_deref()) {
            return self.nein(Code::ZU_VIELE_OFFEN, Sicht::default());
        }
        if frist > server.frist_ms {
            return self.nein(Code::FristUngueltig, Sicht::default());
        }
        self.offen_anlegen(anfrage)
    }

    fn entscheiden(mut self, eingabe: &Value, n: u64) -> Schritt {
        self.merke_anfrage(n);
        let kennung = self.z.kennung(n);
        let pruefer = self.z.pruefer.clone();
        let Some(a) = self.z.anfragen.get_mut(&n) else {
            return self.nein(Code::AnfrageUnbekannt, Sicht::default());
        };
        match a.zustand {
            Anfragezustand::Offen => {}
            Anfragezustand::Abgelaufen => {
                return self.nein(Code::AnfrageAbgelaufen, Sicht::default());
            }
            _ => return self.nein(Code::BereitsEntschieden, Sicht::default()),
        }
        let entscheidung = feld(eingabe, "entscheidung");
        let bytes = herausforderung(&kennung, a, entscheidung);
        let Some(person) = pruefer
            .pruefe(&bytes, feld(eingabe, "nachweis"))
            .ok()
            .filter(|p| form::pseudonym(p))
        else {
            return self.nein(Code::NachweisUngueltig, Sicht::default());
        };
        // version 2, section 4.3: with the duty of a second person the person of the request may refuse, not release
        if a.zweite_person && entscheidung == "erteilen" && person == a.person {
            return self.nein(Code::SELBE_PERSON, Sicht::default());
        }
        a.entscheidend = Some(person);
        a.entschieden_ms = Some(self.jetzt);
        a.vorschau = None;
        if entscheidung == "ablehnen" {
            a.zustand = Anfragezustand::Abgelehnt;
            let zeile = endzeile(kennung.clone(), a, Ende::Abgelehnt);
            self.zeilen.push(zeile);
            return self.fertig(Antwort::Abgelehnt { anfrage: kennung });
        }
        a.zustand = Anfragezustand::Erteilt;
        a.bis = self.jetzt + a.einloesefrist_ms;
        let einloesen_bis_ms = a.bis;
        self.fertig(Antwort::Erteilt {
            anfrage: kennung,
            einloesen_bis_ms,
        })
    }

    /// `entwurf.abnehmen`, stage 4 (section 17): the proof of the human for exactly this content, or
    /// `stelle.nachweis_ungueltig`; then the line `entwurf.abgenommen` with the pseudonym from the proof.
    fn abnehmen(mut self, eingabe: &Value) -> Schritt {
        let inhalt = feld(eingabe, "inhalt").to_owned();
        let bytes = crate::pruefer::herausforderung_abnahme(&inhalt);
        let Some(handelnd) = self
            .z
            .pruefer
            .pruefe(&bytes, feld(eingabe, "nachweis"))
            .ok()
            .filter(|p| form::pseudonym(p))
        else {
            return self.nein(Code::NachweisUngueltig, Sicht::default());
        };
        self.zeilen.push(Protokollzeile::EntwurfAbgenommen {
            handelnd,
            inhalt: inhalt.clone(),
        });
        self.fertig(Antwort::Abgenommen { inhalt })
    }

    fn einloesen(mut self, eingabe: &Value, n: u64) -> Schritt {
        self.merke_anfrage(n);
        let kennung = self.z.kennung(n);
        let neu = digest(eingabe);
        let art = self.ereignis.aufrufer;
        // a request belongs to the kind that asked (version 2, section 4.4): another kind does not learn that it exists
        let Some(a) = self.z.anfragen.get_mut(&n).filter(|a| a.art == art) else {
            return self.nein(Code::AnfrageUnbekannt, Sicht::default());
        };
        let stopp = match a.zustand {
            Anfragezustand::Erteilt => None,
            Anfragezustand::Offen => Some(Code::NichtFreigegeben),
            Anfragezustand::Abgelehnt => Some(Code::AnfrageAbgelehnt),
            Anfragezustand::Abgelaufen => Some(Code::AnfrageAbgelaufen),
            Anfragezustand::Eingeloest => Some(Code::BereitsEingeloest),
        };
        if let Some(code) = stopp {
            return self.nein(code, Sicht::default());
        }
        // section 19.2: a release of a server that is locked by now cannot be redeemed; it stays `erteilt`
        let jetzt = self.jetzt;
        if self
            .z
            .einstellungen
            .mcp
            .get(&a.server)
            .is_some_and(|s| s.gesperrt(jetzt))
        {
            return self.nein(Code::PRUEFDATUM_ABGELAUFEN, Sicht::default());
        }
        let Some(a) = self.z.anfragen.get_mut(&n) else {
            return self.nein(Code::AnfrageUnbekannt, Sicht::default());
        };
        if neu != a.digest {
            return self.nein(Code::DigestAbweichend, Sicht::default());
        }
        a.zustand = Anfragezustand::Eingeloest;
        let zeile = endzeile(kennung.clone(), a, Ende::Eingeloest);
        let digest = a.digest.clone();
        let zusatz = zusatz(a);
        // section 20: the slip binds the call of the holder; only a request of a session (the run of the hub) gets one
        let schein = self
            .z
            .schein
            .as_ref()
            .zip(a.sitzung.as_deref())
            .and_then(|(s, lauf)| {
                let fuer_halter = crate::schein::digest_halter(
                    eingabe.get("argumente"),
                    &a.person,
                    &a.server,
                    a.vorschau_sha256.as_deref(),
                    &a.werkzeug,
                )?;
                s.ausstellen(&kennung, &fuer_halter, lauf, a.entschieden_ms?, a.bis)
            });
        self.zeilen.push(zeile);
        self.fertig(Antwort::Eingeloest {
            anfrage: kennung,
            digest,
            schein,
            zusatz,
        })
    }

    fn stand(self, n: u64) -> Schritt {
        let art = self.ereignis.aufrufer;
        let Some(a) = self.z.anfragen.get(&n).filter(|a| a.art == art) else {
            return self.nein(Code::AnfrageUnbekannt, Sicht::default());
        };
        let laufend = matches!(a.zustand, Anfragezustand::Offen | Anfragezustand::Erteilt);
        let antwort = Antwort::Stand {
            anfrage: self.z.kennung(n),
            zustand: a.zustand,
            frist_bis_ms: laufend.then_some(a.bis),
            zusatz: zusatz(a),
        };
        self.fertig(antwort)
    }

    fn offene(self) -> Schritt {
        let offene = self
            .z
            .anfragen
            .iter()
            .filter(|(_, a)| a.zustand == Anfragezustand::Offen)
            .map(|(n, a)| Offen {
                anfrage: self.z.kennung(*n),
                server: a.server.clone(),
                sitzung: a.sitzung.clone(),
                werkzeug: a.werkzeug.clone(),
                vorschau: a.vorschau.clone(),
                vorschau_sha256: a.vorschau_sha256.clone(),
                digest: a.digest.clone(),
                frist_bis_ms: a.bis,
                // section 21: the view of the release names the class; a server no longer in the settings counts as
                // `unumkehrbar`, like a name without a class
                klasse: self
                    .z
                    .einstellungen
                    .mcp
                    .get(&a.server)
                    .map_or(Klasse::Unumkehrbar, |s| s.klasse(&a.werkzeug)),
            })
            .collect();
        self.fertig(Antwort::Offene(offene))
    }

    /// Stage 4 of `brain_mensch` (addendum `fassung2/pseudonym`, section 4): `true` while the window holds fewer than
    /// [`PSEUDONYM_GRENZE`] requests, and then the request counts; a new window counts from zero.
    fn pseudonym_zaehlen(&mut self) -> bool {
        let fenster = (self.jetzt - self.z.laden_ms) / PSEUDONYM_FENSTER_MS;
        let (alt, zahl) = self.z.pseudonym_fenster;
        let zahl = if alt == fenster { zahl } else { 0 };
        if zahl >= PSEUDONYM_GRENZE {
            return false;
        }
        self.z.pseudonym_fenster = (fenster, zahl + 1);
        true
    }

    /// `person.pseudonym`, stage 4 (section 14.4): for `brain_mensch` first the limit of its window, then the store of the
    /// shell, or `stelle.person_fehler`. The store keeps an identifier of `brain_mensch` under `bm-<kennung>` (addendum
    /// `fassung2/pseudonym`, section 3). A value of the store that is no pseudonym counts as a failure.
    fn pseudonym(mut self, eingabe: &Value) -> Schritt {
        let kennung = feld(eingabe, "kennung");
        let ablage = if self.ereignis.aufrufer == Aufrufer::BrainMensch {
            if !self.pseudonym_zaehlen() {
                return self.nein(Code::PseudonymGrenze, Sicht::default());
            }
            format!("{VORSILBE_MENSCH}{kennung}")
        } else {
            kennung.to_owned()
        };
        let ergebnis = self
            .z
            .personen
            .as_ref()
            .and_then(|p| p.pseudonym(&ablage, self.jetzt))
            .filter(|ps| form::pseudonym(ps));
        match ergebnis {
            Some(pseudonym) => self.fertig(Antwort::Pseudonym { pseudonym }),
            None => self.nein(Code::PersonFehler, Sicht::default()),
        }
    }

    /// The position of the class of a route in `klassen` (contract 2, the lowest first), or `None` for an unknown route.
    fn klasse(&self, route: &str) -> Option<usize> {
        let datei = &self.z.einstellungen.datei;
        let klasse = datei.route(route)?.klasse();
        datei.klassen().iter().position(|k| k == klasse)
    }

    /// The first stage of section 15.3 a request violates, after the rules (stage 1), in this order: session, worker,
    /// route, class, customer, harness, model, effort, count, promises. `None`: the worker is free.
    fn worker_grund(&self, eingabe: &Value) -> Option<Code> {
        let regeln = self.z.worker.as_ref()?;
        let Some(orchestrator) = self.z.sitzungen.get(feld(eingabe, "sitzung")) else {
            return Some(Code::SitzungUnbekannt);
        };
        if orchestrator.orchestrator.is_some() {
            return Some(Code::OrchestratorIstWorker);
        }
        let route = feld(eingabe, "route");
        let Some(klasse) = self.klasse(route) else {
            return Some(Code::RouteUnbekannt);
        };
        // only positions in `klassen` are compared; an orchestrator without a class position allows no worker (fail closed)
        if self
            .klasse(&orchestrator.route)
            .is_none_or(|eigene| klasse > eigene)
        {
            return Some(Code::WorkerKlasseHoeher);
        }
        let kunde = eingabe.get("kunde").and_then(Value::as_str);
        let laufend = eingabe
            .get("laufend")
            .and_then(Value::as_i64)
            .unwrap_or(i64::MAX);
        if kunde != orchestrator.kunde.as_deref() {
            Some(Code::WorkerFremderKunde)
        } else if !regeln.harness.contains(feld(eingabe, "harness")) {
            Some(Code::HarnessNichtErlaubt)
        } else if !regeln.modelle.contains(feld(eingabe, "modell")) {
            Some(Code::ModellNichtErlaubt)
        } else if !regeln.effort.contains(feld(eingabe, "effort")) {
            Some(Code::EffortNichtErlaubt)
        } else if laufend >= regeln.hoechstzahl {
            Some(Code::WorkerHoechstzahl)
        } else if self.z.zusage_zaehler >= ZUSAGE_MAX {
            Some(Code::ZusagenErschoepft)
        } else {
            None
        }
    }

    /// `worker.anfordern`, stage 4 (section 15.3): the checks, then a promise `zs-<laden_ms>-<n>` that holds 30 000 ms and
    /// keeps the orchestrator and the values the worker must start with.
    fn worker(mut self, eingabe: &Value) -> Schritt {
        if self.z.worker.is_none() {
            return self.nein(Code::VorgabeFehlt, Sicht::default());
        }
        if let Some(code) = self.worker_grund(eingabe) {
            return self.nein(code, Sicht::default());
        }
        self.z.zusage_zaehler += 1;
        let n = self.z.zusage_zaehler;
        let bis = self.jetzt + ZUSAGE_FRIST_MS;
        let sitzung = feld(eingabe, "sitzung").to_owned();
        self.merke_zusage(n);
        self.z.zusagen.insert(
            n,
            Zusage {
                orchestrator: sitzung.clone(),
                harness: feld(eingabe, "harness").to_owned(),
                modell: feld(eingabe, "modell").to_owned(),
                effort: feld(eingabe, "effort").to_owned(),
                route: feld(eingabe, "route").to_owned(),
                kunde: eingabe
                    .get("kunde")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                bis,
            },
        );
        let zusage = self.z.zusage_kennung(n);
        self.fertig(Antwort::Frei {
            sitzung,
            zusage,
            zusage_bis_ms: bis,
        })
    }
}

/// Decides one event: stage 0 (time), stage 1 (deadlines), stage 2 (caller), stage 3 (input), stage 4 (the
/// operation). The given state stays as it is; the result holds the new one. No input makes it panic. It copies the state
/// once; the shell uses [`entscheide_mit`] instead.
#[must_use]
pub fn entscheide(zustand: &Zustand, ereignis: &Ereignis, jetzt_ms: i64) -> Ergebnis {
    entscheide_als(zustand, ereignis, None, jetzt_ms)
}

/// [`entscheide`] with the account name the shell measured for the kind `konsole` (version 2, section 4.6, addendum 18.12.2026):
/// the core takes the person of the console from the store of contract 9 under `bm-<konto>`. Without it every operation of
/// `konsole` that needs the person ends with `stelle.person_fehler`. The account name never goes into a line or an answer.
#[must_use]
pub fn entscheide_als(
    zustand: &Zustand,
    ereignis: &Ereignis,
    konto: Option<&str>,
    jetzt_ms: i64,
) -> Ergebnis {
    let mut z = zustand.clone();
    let s = entscheide_mit_als(&mut z, ereignis, konto, jetzt_ms);
    Ergebnis {
        zustand: z,
        antwort: s.antwort,
        zeilen: s.zeilen,
        zeit_ms: s.zeit_ms,
        datei: s.datei,
    }
}

/// Decides one event like [`entscheide`], but changes `zustand` in place and returns the way back (addendum 17.12.2026,
/// M3): no copy of the whole state per event. The shell writes the lines first and, if that fails, takes the way back
/// (section 13.1).
#[must_use]
pub fn entscheide_mit(zustand: &mut Zustand, ereignis: &Ereignis, jetzt_ms: i64) -> Schritt {
    entscheide_mit_als(zustand, ereignis, None, jetzt_ms)
}

/// [`entscheide_mit`] with the account name of the kind `konsole`, as in [`entscheide_als`].
#[must_use]
pub fn entscheide_mit_als(
    zustand: &mut Zustand,
    ereignis: &Ereignis,
    konto: Option<&str>,
    jetzt_ms: i64,
) -> Schritt {
    let rueck = Rueckweg::neu(zustand);
    if !(0..=ZEIT_MAX).contains(&jetzt_ms) {
        return Schritt {
            antwort: Antwort::Nein(Code::ZeitUngueltig),
            zeilen: Vec::new(),
            zeit_ms: zustand.zeit_max,
            rueckweg: rueck,
            datei: None,
        };
    }
    zustand.zeit_max = zustand.zeit_max.max(jetzt_ms);
    let mut lauf = Lauf {
        jetzt: zustand.zeit_max,
        z: zustand,
        rueck,
        zeilen: Vec::new(),
        ereignis,
        konto,
        datei: None,
    };
    let abgelaufen = lauf.fristen();
    let vorgang = &ereignis.vorgang;
    if !vorgang.zugelassen(ereignis.aufrufer) {
        return lauf.nein(Code::AufruferNichtErlaubt, Sicht::default());
    }
    let eingabe = vorgang.eingabe();
    let leer = |e: &Value| e.as_object().is_some_and(Map::is_empty);
    let mensch = ereignis.aufrufer == Aufrufer::BrainMensch;
    let form = match vorgang {
        Vorgang::SitzungStarten(_) => starteingabe(eingabe).is_some(),
        Vorgang::McpAnfragen(_) if mensch => anfragen_mensch_eingabe(eingabe),
        Vorgang::McpAnfragen(_) => felder(eingabe, &ANFRAGEN),
        Vorgang::McpEntscheiden(_) => felder(eingabe, &ENTSCHEIDEN),
        Vorgang::McpEinloesen(_) => felder(eingabe, &EINLOESEN),
        Vorgang::McpStand(_) => felder(eingabe, &STAND),
        Vorgang::PersonPseudonym(_) => pseudonym_eingabe(ereignis.aufrufer, eingabe),
        Vorgang::WorkerAnfordern(_) => felder(eingabe, &WORKER),
        Vorgang::EntwurfAbnehmen(_) => felder(eingabe, &ABNEHMEN),
        Vorgang::EinsichtAnfragen(_) => einsicht::anfragen_eingabe(ereignis.aufrufer, eingabe),
        Vorgang::AntragBestaetigen(_) => felder(eingabe, &einsicht::BESTAETIGEN),
        Vorgang::AntragErgebnis(_) => einsicht::ergebnis_eingabe(ereignis.aufrufer, eingabe),
        Vorgang::PflichtAendern(_) => felder(eingabe, &pflicht::AENDERN),
        Vorgang::HerstellerGewaehren(_) => felder(eingabe, &hersteller::GEWAEHREN),
        Vorgang::HerstellerBeenden(_) => felder(eingabe, &hersteller::BEENDEN),
        Vorgang::HerstellerZugriff(_) => felder(eingabe, &hersteller::ZUGRIFF),
        Vorgang::McpOffene(_) | Vorgang::AblaufPruefen(_) | Vorgang::AntragOffene(_) => {
            leer(eingabe)
        }
    };
    if !form {
        return lauf.nein(Code::EingabeUngueltig, Sicht::default());
    }
    let nummer = lauf.nummer(feld(eingabe, "anfrage"));
    match (vorgang, nummer) {
        (Vorgang::SitzungStarten(_), _) => lauf.starten(eingabe),
        (Vorgang::McpAnfragen(_), _) if mensch => lauf.anfragen_mensch(eingabe),
        (Vorgang::McpAnfragen(_), _) => lauf.anfragen(eingabe),
        (Vorgang::McpOffene(_), _) => lauf.offene(),
        (Vorgang::AblaufPruefen(_), _) => {
            lauf.nonces_aufraeumen();
            lauf.fertig(Antwort::Geprueft { abgelaufen })
        }
        (Vorgang::PersonPseudonym(_), _) => lauf.pseudonym(eingabe),
        (Vorgang::WorkerAnfordern(_), _) => lauf.worker(eingabe),
        (Vorgang::EntwurfAbnehmen(_), _) => lauf.abnehmen(eingabe),
        (Vorgang::EinsichtAnfragen(_), _) => lauf.einsicht_anfragen(eingabe),
        (Vorgang::AntragBestaetigen(_), _) => lauf.antrag_bestaetigen(eingabe),
        (Vorgang::AntragOffene(_), _) => lauf.antrag_offene(),
        (Vorgang::AntragErgebnis(_), _) => lauf.antrag_ergebnis(eingabe),
        (Vorgang::PflichtAendern(_), _) => lauf.pflicht_aendern(eingabe),
        (Vorgang::HerstellerGewaehren(_), _) => lauf.hersteller_gewaehren(eingabe),
        (Vorgang::HerstellerBeenden(_), _) => lauf.hersteller_beenden(eingabe),
        (Vorgang::HerstellerZugriff(_), _) => lauf.hersteller_zugriff(eingabe),
        (_, None) => lauf.nein(Code::AnfrageUnbekannt, Sicht::default()),
        (Vorgang::McpEntscheiden(_), Some(n)) => lauf.entscheiden(eingabe, n),
        (Vorgang::McpEinloesen(_), Some(n)) => lauf.einloesen(eingabe, n),
        (Vorgang::McpStand(_), Some(n)) => lauf.stand(n),
    }
}

mod einsicht;
mod hersteller;
mod pflicht;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod einsicht_tests;

#[cfg(test)]
pub(crate) mod mensch_tests;

#[cfg(test)]
mod m3_tests;

#[cfg(test)]
mod klassen_tests;

#[cfg(test)]
mod schein_tests;

#[cfg(test)]
mod inventar_tests;

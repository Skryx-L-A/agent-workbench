//! The operations of the endpoint of the anchor service and their order of checks (section 8.3).
//!
//! Stages 1 to 5 are the same for every operation; the table [`VORGAENGE`] holds, per operation, its closed form and its
//! own steps. A further operation (for instance the verdict of an export gate in a later cut) is one more row of the
//! table: a name, the required and the optional fields, a form check, a function, and whether its rejections go into
//! the chain.

use serde_json::{Map, Value, json};

use crate::codes::Code;
use crate::json::{GROESSTE_ZAHL, ist_hex, ist_hex64, kanon, lies_streng, sha_wert};
use crate::mengen::Mengenbegrenzung;
use crate::nachweis::{self, Geraetepruefung, MAX_ALTER_MS};
use crate::signatur::{Signierer, Verifizierer, signiert, unterschreiben};
use crate::stamm::Stamm;
use crate::zeilen::{Handelnd, Stelle, Zeile};
use crate::zustand::{Dienst, Freigabe, OffeneNonce, Schein};

/// The longest line in bytes (section 8.1).
pub const ZEILE_GRENZE: usize = 65_536;
/// The most open challenges of one account at any time (section 8.3, `nachweis.anfordern`: "höchstens 16 offene
/// Herausforderungen je Konto"). A challenge is open until it is answered or older than [`MAX_ALTER_MS`].
pub const MAX_OFFENE_NONCES: usize = 16;
/// The longest name of a package in the inbox (section 8.3, `paket`).
pub const PAKET_NAME_GRENZE: usize = 128;
/// The four operations with a proof (section 5.3).
pub const NACHWEIS_ARTEN: [&str; 4] = [
    "kern.bestaetigen",
    "kern.zurueck",
    "kern.abbrechen",
    "freigabe.erteilen",
];

/// The caller as the platform measured it (`peerkanal`). No field of the request names the caller (section 6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// The account of the peer; `None` if it could not be measured.
    pub konto: Option<String>,
    /// The peer runs in an enclosure (sandbox, `AppContainer`, restricted token).
    pub eingeschlossen: bool,
}

/// What the service needs from its platform while it handles one request.
pub trait Eingang {
    /// Copies the package `name` from the inbox into the own state (no link, a regular file) and returns the sha256 of
    /// the copy; `None` if it cannot be read (step 7).
    fn paket_kopieren(&mut self, name: &str) -> Option<String>;
    /// A new nonce of 32 lower hex for challenge number `zaehler`. The real platform takes 16 random bytes.
    fn nonce(&mut self, zaehler: u64) -> String;
    /// The rollout slip that lies in `ausrollen/` now.
    fn liegender_schein(&self) -> Liegend;
}

/// What lies as `schein.json` in the folder `ausrollen/`: the slip the rollout would take at its next start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Liegend {
    /// No file.
    Keiner,
    /// The slip with this id.
    Schein(String),
    /// A file is there or may be there, but its id is not readable.
    Unlesbar,
}

impl Liegend {
    /// The slip `kennung` lies there, or it cannot be ruled out (fail closed).
    #[must_use]
    pub fn vielleicht(&self, kennung: &str) -> bool {
        match self {
            Liegend::Keiner => false,
            Liegend::Schein(k) => k == kennung,
            Liegend::Unlesbar => true,
        }
    }
}

/// Everything one request is handled with.
pub struct Umgebung<'a> {
    /// The root file, read once at the start from its fixed place.
    pub stamm: &'a Stamm,
    /// Now.
    pub jetzt_ms: u64,
    /// The time the service was loaded (part of the slip id).
    pub laden_ms: u64,
    /// The check of the signatures of build slips.
    pub signaturen: &'a dyn Verifizierer,
    /// The check of device proofs.
    pub geraete: &'a dyn Geraetepruefung,
    /// The key of the service for rollout slips.
    pub signierer: &'a dyn Signierer,
    /// Inbox and nonces.
    pub eingang: &'a mut dyn Eingang,
    /// The running version is proven by the chain of the rollout (R1, section 8.6, [`crate::nachfuehren`]). Without
    /// it the orchestrator alone confirms nothing: `kern.bestaetigen` and `kern.zurueck` without a proof end with
    /// `anker.mensch_noetig` (fail closed).
    pub stand_belegt: bool,
}

/// The result of one request.
#[derive(Debug, Clone, PartialEq)]
pub struct Ergebnis {
    /// The answer line as a value: `{"ok": true, ...}` or `{"ok": false, "code", "grund"}`.
    pub antwort: Value,
    /// The lines for the chain.
    pub zeilen: Vec<Zeile>,
    /// A new signed rollout slip for the folder `ausrollen/`, if one was issued.
    pub ausrollschein: Option<Value>,
}

/// One running request: the environment, the state, the measured role, the lines and a new slip.
pub struct Lauf<'u, 'a> {
    u: &'u mut Umgebung<'a>,
    z: &'u mut Dienst,
    orchestrator: bool,
    konto: String,
    zeilen: Vec<Zeile>,
    schein: Option<Value>,
}

/// One row of the table of operations.
pub struct Vorgang {
    /// The value of `op`.
    pub name: &'static str,
    /// Required fields besides `op`.
    pub pflicht: &'static [&'static str],
    /// Optional fields.
    pub frei: &'static [&'static str],
    /// The form of the fields themselves (stage 5).
    pub form: fn(&Map<String, Value>) -> bool,
    /// The steps after stage 5.
    pub ausfuehren: fn(&mut Lauf<'_, '_>, &Map<String, Value>) -> Result<Value, Code>,
    /// A rejection from stage 4 on writes `kern.abgelehnt` with `stelle` `dienst`.
    pub kette: bool,
}

const NACHWEIS: &[&str] = &["nachweis", "nonce"];

/// The operations of section 8.3.
pub const VORGAENGE: [Vorgang; 7] = [
    Vorgang {
        name: "kern.stand",
        pflicht: &[],
        frei: &[],
        form: form_frei,
        ausfuehren: stand,
        kette: false,
    },
    Vorgang {
        name: "nachweis.anfordern",
        pflicht: &["art", "bezug"],
        frei: &[],
        form: form_anfordern,
        ausfuehren: anfordern,
        kette: false,
    },
    Vorgang {
        name: "kern.bestaetigen",
        pflicht: &["paket", "bauschein", "begruendung"],
        frei: NACHWEIS,
        form: form_bestaetigen,
        ausfuehren: bestaetigen,
        kette: true,
    },
    Vorgang {
        name: "kern.zurueck",
        pflicht: &["ziel_paket_sha256", "begruendung"],
        frei: NACHWEIS,
        form: form_zurueck,
        ausfuehren: zurueck,
        kette: true,
    },
    Vorgang {
        name: "kern.abbrechen",
        pflicht: &["kennung"],
        frei: NACHWEIS,
        form: form_abbrechen,
        ausfuehren: abbrechen,
        kette: true,
    },
    Vorgang {
        name: "freigabe.erteilen",
        pflicht: &["art", "digest", "frist_ms"],
        frei: NACHWEIS,
        form: form_erteilen,
        ausfuehren: erteilen,
        kette: false,
    },
    Vorgang {
        name: "freigabe.pruefen",
        pflicht: &["art", "digest"],
        frei: &[],
        form: form_art_digest,
        ausfuehren: pruefen,
        kette: false,
    },
];

fn ablehnung(code: Code) -> Value {
    json!({"ok": false, "code": code.text(), "grund": code.grund()})
}

/// Handles one request line (without its LF) after section 8.3 with the operations of [`VORGAENGE`].
pub fn bearbeite(u: &mut Umgebung<'_>, z: &mut Dienst, peer: &Peer, zeile: &[u8]) -> Ergebnis {
    bearbeite_mit(&VORGAENGE, u, z, peer, zeile)
}

/// Like [`bearbeite`], with a table of operations of its own (the table of a later cut has one row more).
pub fn bearbeite_mit(
    tabelle: &[Vorgang],
    u: &mut Umgebung<'_>,
    z: &mut Dienst,
    peer: &Peer,
    zeile: &[u8],
) -> Ergebnis {
    // Stages 1 to 3: line, canonical form, operation. Before stage 4 the operation is unknown: no line.
    let e = match lesen(zeile) {
        Ok(e) => e,
        Err(code) => {
            return Ergebnis {
                antwort: ablehnung(code),
                zeilen: Vec::new(),
                ausrollschein: None,
            };
        }
    };
    let Some(v) = e
        .get("op")
        .and_then(Value::as_str)
        .and_then(|op| tabelle.iter().find(|v| v.name == op))
    else {
        return Ergebnis {
            antwort: ablehnung(Code::OpUnbekannt),
            zeilen: Vec::new(),
            ausrollschein: None,
        };
    };
    let mut lauf = Lauf {
        orchestrator: false,
        konto: String::new(),
        u,
        z,
        zeilen: Vec::new(),
        schein: None,
    };
    let ausgang = stufen(&mut lauf, v, peer, &e);
    let liegend = lauf.u.eingang.liegender_schein();
    aufraeumen(lauf.z, lauf.u.jetzt_ms, &liegend);
    match ausgang {
        Ok(antwort) => Ergebnis {
            antwort,
            zeilen: lauf.zeilen,
            ausrollschein: lauf.schein,
        },
        Err(code) => {
            if v.kette {
                lauf.zeilen.push(Zeile::Abgelehnt {
                    code,
                    kennung: None,
                    stelle: Stelle::Dienst,
                    vorgang: v.name.to_owned(),
                });
            }
            Ergebnis {
                antwort: ablehnung(code),
                zeilen: lauf.zeilen,
                ausrollschein: None,
            }
        }
    }
}

/// Before the state is written: drops challenges older than [`MAX_ALTER_MS`], approvals at or after their `bis_ms`,
/// slips at or after their `bis_ms` whose line the service took over or which it aborted, and aborts of slips that are
/// neither kept nor `liegend` in `ausrollen/` (section 8.4). A challenge exactly [`MAX_ALTER_MS`] old stays. A slip
/// without a line taken over stays after its `bis_ms`: the rollout may still write its line (A5 checks the time only at
/// the start), and the service never drops a slip before it took its line over (decision of the orchestrator,
/// 21.12.2026).
///
/// An abort stays while its slip lies in `ausrollen/`, even past `bis_ms`: a clock that goes back makes the slip valid
/// again, and only the abort stops it in A5. Before, this comment said "An aborted slip never has a line"; that holds
/// only for a clock that never goes back (decision of the orchestrator, 22.12.2026).
pub fn aufraeumen(z: &mut Dienst, jetzt_ms: u64, liegend: &Liegend) {
    z.offene_nonces
        .retain(|o| jetzt_ms.saturating_sub(o.ausgestellt_ms) <= MAX_ALTER_MS);
    z.freigaben.retain(|f| jetzt_ms < f.bis_ms);
    let abbrueche = &z.abbrueche;
    z.scheine
        .retain(|s| jetzt_ms < s.bis_ms || !(s.uebernommen || abbrueche.contains(&s.kennung)));
    let scheine = &z.scheine;
    z.abbrueche
        .retain(|a| liegend.vielleicht(a) || scheine.iter().any(|s| s.kennung == *a));
}

/// Stages 1 and 2: the line as an object in canonical form.
fn lesen(zeile: &[u8]) -> Result<Map<String, Value>, Code> {
    if zeile.len() > ZEILE_GRENZE {
        return Err(Code::ZuGross);
    }
    let wert = lies_streng(zeile).ok_or(Code::NichtKanonisch)?;
    if kanon(&wert).as_deref().map(str::as_bytes) != Some(zeile) {
        return Err(Code::NichtKanonisch);
    }
    match wert {
        Value::Object(e) => Ok(e),
        _ => Err(Code::OpUnbekannt),
    }
}

/// Stages 4 and 5, then the steps of the operation.
fn stufen(
    lauf: &mut Lauf<'_, '_>,
    v: &Vorgang,
    peer: &Peer,
    e: &Map<String, Value>,
) -> Result<Value, Code> {
    let konto = peer.konto.as_deref().ok_or(Code::Peer)?;
    if peer.eingeschlossen {
        return Err(Code::Peer);
    }
    lauf.orchestrator = konto == lauf.u.stamm.orchestrator_konto;
    konto.clone_into(&mut lauf.konto);
    if !form_geschlossen(v, e) || !(v.form)(e) {
        return Err(Code::EingabeUngueltig);
    }
    (v.ausfuehren)(lauf, e)
}

/// The closed form: every required field, nothing outside the table, `nachweis` and `nonce` both or none, `nonce` 32 hex.
fn form_geschlossen(v: &Vorgang, e: &Map<String, Value>) -> bool {
    let felder = || e.keys().filter(|k| k.as_str() != "op");
    let bekannt = |k: &String| v.pflicht.contains(&k.as_str()) || v.frei.contains(&k.as_str());
    if !v.pflicht.iter().all(|p| e.contains_key(*p)) || !felder().all(bekannt) {
        return false;
    }
    if e.contains_key("nachweis") != e.contains_key("nonce") {
        return false;
    }
    e.get("nonce")
        .is_none_or(|n| n.as_str().is_some_and(|n| ist_hex(n, 32)))
}

fn text<'e>(e: &'e Map<String, Value>, feld: &str) -> Option<&'e str> {
    e.get(feld).and_then(Value::as_str)
}

fn form_frei(_e: &Map<String, Value>) -> bool {
    true
}

fn form_anfordern(e: &Map<String, Value>) -> bool {
    let art_ok = text(e, "art").is_some_and(|a| NACHWEIS_ARTEN.contains(&a));
    let bezug_ok = text(e, "bezug").is_some_and(|b| (1..=128).contains(&b.chars().count()));
    art_ok && bezug_ok
}

fn form_bestaetigen(e: &Map<String, Value>) -> bool {
    text(e, "paket").is_some_and(paket_name_ok) && text(e, "begruendung").is_some()
}

/// A name in the inbox (section 8.3): `^[A-Za-z0-9._-]{1,128}$`, never `.` or `..`. No path reaches the platform.
#[must_use]
pub fn paket_name_ok(name: &str) -> bool {
    let zeichen = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
    (1..=PAKET_NAME_GRENZE).contains(&name.len())
        && name.bytes().all(zeichen)
        && name != "."
        && name != ".."
}

fn form_zurueck(e: &Map<String, Value>) -> bool {
    text(e, "ziel_paket_sha256").is_some_and(ist_hex64) && text(e, "begruendung").is_some()
}

fn form_abbrechen(e: &Map<String, Value>) -> bool {
    text(e, "kennung").is_some()
}

fn form_art_digest(e: &Map<String, Value>) -> bool {
    text(e, "art").is_some() && text(e, "digest").is_some_and(ist_hex64)
}

fn form_erteilen(e: &Map<String, Value>) -> bool {
    let frist_ok = e
        .get("frist_ms")
        .and_then(Value::as_u64)
        .is_some_and(|f| (1000..=600_000).contains(&f));
    frist_ok && form_art_digest(e)
}

/// A reason: 1 to 500 characters, no control character (step 6).
#[must_use]
pub fn begruendung_ok(text: &str) -> bool {
    let steuer = |c: char| c < '\u{20}' || ('\u{7f}'..='\u{9f}').contains(&c);
    (1..=500).contains(&text.chars().count()) && !text.chars().any(steuer)
}

impl Lauf<'_, '_> {
    /// Section 6.2: a proof decides first; without one only the measured orchestrator account counts.
    fn berechtigung(
        &mut self,
        e: &Map<String, Value>,
        art: &str,
        bezug: &str,
        orchestrator_darf: bool,
    ) -> Result<(Handelnd, Option<String>), Code> {
        if let Some(n) = e.get("nachweis") {
            let nonce = text(e, "nonce").ok_or(Code::EingabeUngueltig)?;
            let person = nachweis::pruefe(
                self.u.stamm,
                self.z,
                n,
                nonce,
                art,
                bezug,
                self.u.jetzt_ms,
                self.u.geraete,
            )?;
            return Ok((Handelnd::Mensch, Some(person)));
        }
        self.ohne_nachweis(orchestrator_darf)?;
        Ok((Handelnd::Orchestrator, None))
    }

    /// Without a proof only the measured orchestrator acts, and only where it may (section 6.2).
    fn ohne_nachweis(&self, orchestrator_darf: bool) -> Result<(), Code> {
        if !self.orchestrator {
            return Err(Code::NachweisFehlt);
        }
        if !orchestrator_darf {
            return Err(Code::MenschNoetig);
        }
        Ok(())
    }

    /// Issues a signed rollout slip (section 7.3) and writes `kern.bestaetigt`.
    ///
    /// A slip of the way back also binds the running version it starts from (`von_paket_sha256`, section 7.5). A slip
    /// sets `bestaetigt_teile`, a slip of the way back only with a human proof; it keeps the value before, which an abort
    /// gives back (section 8.3, R1).
    fn schein_ausstellen(
        &mut self,
        aktion: &str,
        bauschein: &Value,
        b: &Bauschein,
        wer: (Handelnd, Option<String>),
        begruendung: &str,
    ) -> Result<Value, Code> {
        let stamm = self.u.stamm;
        let mensch = wer.0 == Handelnd::Mensch;
        self.z.schein_zaehler += 1;
        let kennung = format!("as-{}-{}", self.u.laden_ms, self.z.schein_zaehler);
        let ab = self.u.jetzt_ms.saturating_add(stamm.wartefrist_ms);
        let bis = ab.saturating_add(stamm.schein_frist_ms);
        let mut daten = Map::new();
        for (k, w) in [
            ("art", json!("ausrollschein")),
            ("fassung", json!(1)),
            ("kennung", json!(kennung)),
            ("aktion", json!(aktion)),
            ("paket_sha256", json!(b.paket_sha256)),
            ("kern_fassung", json!(b.kern_fassung)),
            ("ab_ms", json!(ab)),
            ("bis_ms", json!(bis)),
            ("bauschein", bauschein.clone()),
        ] {
            daten.insert(k.to_owned(), w);
        }
        if aktion == "zurueck" {
            daten.insert(
                "von_paket_sha256".to_owned(),
                json!(self.z.laufend.paket_sha256),
            );
        }
        self.schein = Some(unterschreiben(daten, self.u.signierer).ok_or(Code::Intern)?);
        // a way back sets the confirmed parts only with a human proof (section 8.3, `kern.zurueck`)
        let setzt_teile = aktion != "zurueck" || mensch;
        let teile_vorher = if setzt_teile {
            self.z
                .bestaetigt_teile
                .replace(b.anker_teile_sha256.clone())
        } else {
            None
        };
        self.z.scheine.push(Schein {
            kennung: kennung.clone(),
            aktion: aktion.to_owned(),
            paket_sha256: b.paket_sha256.clone(),
            kern_fassung: b.kern_fassung,
            ab_ms: ab,
            bis_ms: bis,
            bauschein: Some(bauschein.clone()),
            setzt_teile,
            teile_vorher,
            uebernommen: false,
        });
        self.zeilen.push(Zeile::Bestaetigt {
            aktion: aktion.to_owned(),
            begruendung_sha256: formate::kette::sha256_hex(begruendung.as_bytes()),
            handelnd: wer.0,
            kennung: kennung.clone(),
            kern_fassung: b.kern_fassung,
            paket_sha256: b.paket_sha256.clone(),
            person: wer.1,
            quelle: b.quelle.clone(),
        });
        Ok(
            json!({"ok": true, "ergebnis": "bestaetigt", "kennung": kennung, "ab_ms": ab, "bis_ms": bis}),
        )
    }
}

/// The data of a build slip in its closed form (section 7.2).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    missing_docs,
    reason = "the fields are named like the fields of section 7.2"
)]
pub struct Bauschein {
    pub quelle: String,
    pub zweig: String,
    pub plattform: String,
    pub kern_fassung: u64,
    pub paket_sha256: String,
    pub anker_teile_sha256: String,
}

const BAUSCHEIN_FELDER: [&str; 9] = [
    "art",
    "fassung",
    "kid",
    "quelle",
    "zweig",
    "plattform",
    "kern_fassung",
    "paket_sha256",
    "anker_teile_sha256",
];

/// The build slip `b` in its closed form, or `None` (the signature is checked apart).
#[must_use]
pub fn bauschein_form(b: &Value) -> Option<Bauschein> {
    let d = crate::signatur::daten_von(b)?;
    if d.len() != BAUSCHEIN_FELDER.len() || !BAUSCHEIN_FELDER.iter().all(|f| d.contains_key(*f)) {
        return None;
    }
    let s = |f: &str| d.get(f).and_then(Value::as_str).map(str::to_owned);
    let fassung_ok = d.get("fassung").and_then(Value::as_u64) == Some(1);
    let kern_fassung = d
        .get("kern_fassung")
        .and_then(Value::as_u64)
        .filter(|f| (1..=GROESSTE_ZAHL).contains(f))?;
    let paket_sha256 = s("paket_sha256").filter(|p| ist_hex64(p))?;
    let anker_teile_sha256 = s("anker_teile_sha256").filter(|p| ist_hex64(p))?;
    if s("art").as_deref() != Some("bauschein") || !fassung_ok || s("kid").is_none() {
        return None;
    }
    Some(Bauschein {
        quelle: s("quelle")?,
        zweig: s("zweig")?,
        plattform: s("plattform")?,
        kern_fassung,
        paket_sha256,
        anker_teile_sha256,
    })
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "every row of the table of operations has the same signature"
)]
fn stand(lauf: &mut Lauf<'_, '_>, _e: &Map<String, Value>) -> Result<Value, Code> {
    let l = &lauf.z.laufend;
    Ok(
        json!({"ok": true, "ergebnis": "stand", "kern_fassung": l.kern_fassung, "paket_sha256": l.paket_sha256}),
    )
}

fn anfordern(lauf: &mut Lauf<'_, '_>, e: &Map<String, Value>) -> Result<Value, Code> {
    let (art, bezug) = (text(e, "art"), text(e, "bezug"));
    let (Some(art), Some(bezug)) = (art, bezug) else {
        return Err(Code::EingabeUngueltig);
    };
    let jetzt = lauf.u.jetzt_ms;
    // at most MAX_OFFENE_NONCES open challenges per account within MAX_ALTER_MS (exactly MAX_ALTER_MS old still counts)
    let mut grenze = Mengenbegrenzung::neu(MAX_OFFENE_NONCES, MAX_ALTER_MS.saturating_add(1));
    let mut zeiten: Vec<u64> = lauf
        .z
        .offene_nonces
        .iter()
        .filter(|o| o.konto == lauf.konto)
        .map(|o| o.ausgestellt_ms.min(jetzt))
        .collect();
    zeiten.sort_unstable();
    for t in zeiten {
        grenze.zulassen(&lauf.konto, t);
    }
    if !grenze.zulassen(&lauf.konto, jetzt) {
        return Err(Code::ZuViele);
    }
    lauf.z.nonce_zaehler += 1;
    let nonce = lauf.u.eingang.nonce(lauf.z.nonce_zaehler);
    lauf.z.offene_nonces.push(OffeneNonce {
        nonce: nonce.clone(),
        art: art.to_owned(),
        bezug: bezug.to_owned(),
        konto: lauf.konto.clone(),
        ausgestellt_ms: jetzt,
    });
    Ok(json!({"ok": true, "ergebnis": "herausforderung", "nonce": nonce, "ausgestellt_ms": jetzt}))
}

fn bestaetigen(lauf: &mut Lauf<'_, '_>, e: &Map<String, Value>) -> Result<Value, Code> {
    let stamm = lauf.u.stamm;
    // 6. reason
    let begruendung = text(e, "begruendung")
        .filter(|b| begruendung_ok(b))
        .ok_or(Code::Begruendung)?;
    // 7. without a proof only the orchestrator gets this far: the account before the copy (finding N1 of the review of
    //    the platform), then the package: copy, sha256 over the copy
    if !e.contains_key("nachweis") {
        lauf.ohne_nachweis(stamm.orchestrator_bestaetigt)?;
    }
    let paket = text(e, "paket").ok_or(Code::PaketUnlesbar)?;
    let paket_sha = lauf
        .u
        .eingang
        .paket_kopieren(paket)
        .ok_or(Code::PaketUnlesbar)?;
    // 8. permission, reference the sha256 of the copy
    let wer = lauf.berechtigung(
        e,
        "kern.bestaetigen",
        &paket_sha,
        stamm.orchestrator_bestaetigt,
    )?;
    // 9. to 15. the build slip
    let roh = e.get("bauschein").ok_or(Code::BauscheinForm)?;
    let b = bauschein_form(roh).ok_or(Code::BauscheinForm)?;
    if !signiert(roh, &stamm.schluessel_bau, lauf.u.signaturen) {
        return Err(Code::Signatur);
    }
    if b.paket_sha256 != paket_sha {
        return Err(Code::PaketAbweichend);
    }
    if b.zweig != stamm.hauptzweig {
        return Err(Code::Zweig);
    }
    if b.plattform != stamm.plattform.text() {
        return Err(Code::Plattform);
    }
    if stamm.gesperrt.contains(&paket_sha) {
        return Err(Code::Gesperrt);
    }
    if b.kern_fassung <= lauf.z.hoechste_fassung {
        return Err(Code::Rueckschritt);
    }
    // 16. the anchor parts change only with a human (M2, decision E3): the orchestrator alone needs the parts of the
    //     running version and of the version the service confirmed last
    if wer.0 == Handelnd::Orchestrator {
        teile_wie_bestaetigt(&*lauf.z, lauf.u.stand_belegt, &b.anker_teile_sha256)?;
    }
    // 17. slip
    let antwort = lauf.schein_ausstellen("ausrollen", roh, &b, wer, begruendung)?;
    lauf.z.hoechste_fassung = b.kern_fassung;
    Ok(antwort)
}

fn zurueck(lauf: &mut Lauf<'_, '_>, e: &Map<String, Value>) -> Result<Value, Code> {
    let stamm = lauf.u.stamm;
    let begruendung = text(e, "begruendung")
        .filter(|b| begruendung_ok(b))
        .ok_or(Code::Begruendung)?;
    let ziel = text(e, "ziel_paket_sha256").ok_or(Code::EingabeUngueltig)?;
    let wer = lauf.berechtigung(e, "kern.zurueck", ziel, stamm.orchestrator_bestaetigt)?;
    // only to the one predecessor (section 7.5)
    let vor = lauf
        .z
        .vorgaenger
        .clone()
        .filter(|v| v.paket_sha256 == ziel)
        .ok_or(Code::Rueckweg)?;
    // at most one open slip of the way back per target
    let jetzt = lauf.u.jetzt_ms;
    let z = &*lauf.z;
    let offen = z.scheine.iter().any(|s| {
        s.aktion == "zurueck"
            && s.paket_sha256 == ziel
            && jetzt < s.bis_ms
            && !z.abbrueche.contains(&s.kennung)
    });
    if offen {
        return Err(Code::Rueckweg);
    }
    if stamm.gesperrt.iter().any(|g| g == ziel) {
        return Err(Code::Gesperrt);
    }
    // the way back changes the anchor parts only with a human (M2): the orchestrator alone needs the parts of the
    // running version and of the version the service confirmed last, as in step 16
    if wer.0 == Handelnd::Orchestrator {
        teile_wie_bestaetigt(&*lauf.z, lauf.u.stand_belegt, &vor.anker_teile_sha256)?;
    }
    let b = bauschein_form(&vor.bauschein).ok_or(Code::Intern)?;
    lauf.schein_ausstellen("zurueck", &vor.bauschein, &b, wer, begruendung)
}

/// Step 16 for the orchestrator alone: parts other than those of the running version need a human
/// (`anker.mensch_noetig`); parts of the running version that differ from the parts confirmed last wait for a slip that
/// never rolled out, and only a human confirmation ends that (`anker.teile_ausstehend`, R1). A running version the chain
/// of the rollout does not prove is unknown: then any parts need a human (`anker.mensch_noetig`, section 8.6).
fn teile_wie_bestaetigt(z: &Dienst, stand_belegt: bool, teile: &str) -> Result<(), Code> {
    if !stand_belegt || teile != z.laufend.anker_teile_sha256 {
        return Err(Code::MenschNoetig);
    }
    if z.bestaetigt_teile.as_deref().is_some_and(|t| t != teile) {
        return Err(Code::TeileAusstehend);
    }
    Ok(())
}

fn abbrechen(lauf: &mut Lauf<'_, '_>, e: &Map<String, Value>) -> Result<Value, Code> {
    // stage 5 checked the field; a missing one here is an internal error
    let kennung = text(e, "kennung").ok_or(Code::Intern)?;
    // the orchestrator may always abort: aborting loosens nothing
    lauf.berechtigung(e, "kern.abbrechen", kennung, true)?;
    let jetzt = lauf.u.jetzt_ms;
    let z = &mut *lauf.z;
    let offen = z.scheine.iter().any(|s| {
        s.kennung == kennung && jetzt < s.ab_ms && !z.abbrueche.iter().any(|a| a == kennung)
    });
    if !offen {
        return Err(Code::ScheinUnbekannt);
    }
    z.abbrueche.push(kennung.to_owned());
    z.teile_freigeben();
    lauf.zeilen.push(Zeile::Abgelehnt {
        code: Code::Abgebrochen,
        kennung: Some(kennung.to_owned()),
        stelle: Stelle::Dienst,
        vorgang: "kern.abbrechen".to_owned(),
    });
    Ok(json!({"ok": true, "ergebnis": "abgebrochen", "kennung": kennung}))
}

fn erteilen(lauf: &mut Lauf<'_, '_>, e: &Map<String, Value>) -> Result<Value, Code> {
    let stamm = lauf.u.stamm;
    let (Some(art), Some(digest), Some(frist)) = (
        text(e, "art"),
        text(e, "digest"),
        e.get("frist_ms").and_then(Value::as_u64),
    ) else {
        return Err(Code::EingabeUngueltig);
    };
    if !stamm.freigabe_arten.iter().any(|a| a == art) {
        return Err(Code::ArtUnbekannt);
    }
    let darf = stamm.orchestrator_arten.iter().any(|a| a == art);
    let bezug = sha_wert(&json!({"art": art, "digest": digest})).ok_or(Code::Intern)?;
    lauf.berechtigung(e, "freigabe.erteilen", &bezug, darf)?;
    let bis = lauf.u.jetzt_ms.saturating_add(frist);
    lauf.z.freigaben.push(Freigabe {
        art: art.to_owned(),
        digest: digest.to_owned(),
        bis_ms: bis,
        verbraucht: false,
    });
    Ok(json!({"ok": true, "ergebnis": "erteilt", "bis_ms": bis}))
}

fn pruefen(lauf: &mut Lauf<'_, '_>, e: &Map<String, Value>) -> Result<Value, Code> {
    let (Some(art), Some(digest)) = (text(e, "art"), text(e, "digest")) else {
        return Err(Code::EingabeUngueltig);
    };
    let passt = |f: &Freigabe| f.art == art && f.digest == digest;
    if !lauf.z.freigaben.iter().any(passt) {
        return Err(Code::KeineFreigabe);
    }
    let i = lauf
        .z
        .freigaben
        .iter()
        .rposition(|f| passt(f) && !f.verbraucht)
        .ok_or(Code::FreigabeVerbraucht)?;
    let f = &mut lauf.z.freigaben[i];
    if lauf.u.jetzt_ms >= f.bis_ms {
        return Err(Code::FreigabeAbgelaufen);
    }
    f.verbraucht = true;
    Ok(json!({"ok": true, "ergebnis": "gilt"}))
}

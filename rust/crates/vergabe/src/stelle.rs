//! The assignment point (contract vergabe, sections 3 and 5 to 7, with the supplement in section 13). Pure: the time comes
//! as `jetzt_ms`, the key of the assignment point as a [`Signierer`], random codes from the caller as their sha256.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::codes::Code;
use crate::form::{
    GROESSTE_NACHRICHT, Signierer, antwort_binden, felder_genau, ganzzahl, geraet_von, ist_hex,
    ist_kopplung, ist_kopplungscode, ist_person, ist_sitzung, ist_vergabe, lies_streng,
    schluessel_lesen, schluessel_text, signatur_gilt, signatur_lesen, text, unterschreiben,
    zahlen_sicher, zeit,
};

/// How long a coupling code and a waiting coupling live, in ms (sections 3.1 and 3.2).
pub const KOPPLUNG_FRIST: i64 = 600_000;

/// How long a revocation waits for the end outcomes, in ms (section 5).
pub const WIDERRUF_FRIST: i64 = 600_000;

/// How far `zeit_ms` of a request may lie from the clock, in ms (section 4.2).
pub const ZEIT_SPIELRAUM: i64 = 60_000;

/// The longest validity of an assignment, in ms (section 4.3).
pub const LAENGSTE_GUELTIGKEIT: i64 = 600_000;

/// The largest counter of an identifier: ten digits.
const GROESSTER_ZAEHLER: u64 = 9_999_999_999;

/// A request of a human for an assignment (section 4.3).
#[derive(Debug, Clone, Copy)]
pub struct Anforderung<'a> {
    /// The pseudonym of the person who asks.
    pub person: &'a str,
    /// The identifier of the device.
    pub geraet: &'a str,
    /// The start structure (contract 1, without `sitzung` and `marker`).
    pub start: &'a Map<String, Value>,
    /// The path rule of the device (section 13 point 3).
    pub pfadform: start::Pfadform,
    /// The validity in ms, 1 to [`LAENGSTE_GUELTIGKEIT`].
    pub gueltig_ms: i64,
}

/// Who revokes a coupling (section 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wer<'a> {
    /// The person of the coupling (pseudonym).
    Person(&'a str),
    /// An admin of the server.
    Admin,
}

#[derive(Debug, Clone)]
struct CodeEintrag {
    person: String,
    bis_ms: i64,
    verbraucht: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VorgangZustand {
    Wartet,
    Gekoppelt,
    Abgelehnt,
    Abgelaufen,
}

#[derive(Debug, Clone)]
struct Vorgang {
    geraet: String,
    schluessel: [u8; 32],
    person: String,
    seit_ms: i64,
    zustand: VorgangZustand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kopplung {
    Aktiv,
    WiderrufLaeuft { seit_ms: i64 },
    Widerrufen,
}

#[derive(Debug, Clone)]
struct Geraet {
    schluessel: [u8; 32],
    person: String,
    kopplung: Kopplung,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Art {
    Vergabe,
    Abbrechen,
}

#[derive(Debug, Clone)]
struct Bereit {
    vergabe: String,
    art: Art,
    nachricht: Map<String, Value>,
}

#[derive(Debug, Clone)]
struct VergabeEintrag {
    geraet: String,
    person: String,
    abgeholt: bool,
    abbruch: bool,
    start: Option<Map<String, Value>>,
    ende: Option<Map<String, Value>>,
}

/// The state of the assignment point. Not saved in this version: a restart starts empty, and the load time in every
/// identifier keeps it unique over restarts (as contract 6).
#[derive(Debug, Clone)]
pub struct Stelle {
    laden_ms: i64,
    server_schluessel: [u8; 32],
    zaehler: u64,
    kp_zaehler: u64,
    codes: BTreeMap<String, CodeEintrag>,
    vorgaenge: BTreeMap<String, Vorgang>,
    geraete: BTreeMap<String, Geraet>,
    folgen: BTreeMap<String, i64>,
    vergaben: BTreeMap<String, VergabeEintrag>,
    reihen: BTreeMap<String, Vec<Bereit>>,
}

impl Stelle {
    /// A new, empty assignment point with its load time and its public key.
    #[must_use]
    pub fn neu(laden_ms: i64, server_schluessel: [u8; 32]) -> Stelle {
        Stelle {
            laden_ms,
            server_schluessel,
            zaehler: 0,
            kp_zaehler: 0,
            codes: BTreeMap::new(),
            vorgaenge: BTreeMap::new(),
            geraete: BTreeMap::new(),
            folgen: BTreeMap::new(),
            vergaben: BTreeMap::new(),
            reihen: BTreeMap::new(),
        }
    }

    /// A human made a coupling code (section 3.1). The core gets only its sha256 (lower hex).
    ///
    /// # Errors
    /// `vg.form` for a hash or person out of form, `vg.code_ungueltig` for a hash that exists already.
    pub fn code_anlegen(
        &mut self,
        code_sha256: &str,
        person: &str,
        jetzt_ms: i64,
    ) -> Result<(), Code> {
        self.fristen(jetzt_ms);
        if !ist_hex(code_sha256, 64) || !ist_person(person) {
            return Err(Code::Form);
        }
        if self.codes.contains_key(code_sha256) {
            return Err(Code::CodeUngueltig);
        }
        self.codes.insert(
            code_sha256.to_owned(),
            CodeEintrag {
                person: person.to_owned(),
                bis_ms: jetzt_ms.saturating_add(KOPPLUNG_FRIST),
                verbraucht: false,
            },
        );
        Ok(())
    }

    /// A human decides on a waiting coupling (section 3.2, step 4). `anmeldung_ms` is the time of the sign-in that the
    /// decision rests on; a confirmation needs one after the start of the coupling.
    ///
    /// # Errors
    /// `vg.nicht_gekoppelt` for an unknown coupling, `vg.person_fremd`, `vg.kopplung_abgelaufen`,
    /// `vg.kopplung_abgelehnt` (decided already), `vg.anmeldung_alt`.
    pub fn kopplung_entscheiden(
        &mut self,
        kopplung: &str,
        person: &str,
        bestaetigen: bool,
        anmeldung_ms: i64,
        jetzt_ms: i64,
    ) -> Result<(), Code> {
        self.fristen(jetzt_ms);
        let Some(v) = self.vorgaenge.get(kopplung).cloned() else {
            return Err(Code::NichtGekoppelt);
        };
        if v.person != person {
            return Err(Code::PersonFremd);
        }
        match v.zustand {
            VorgangZustand::Wartet => {}
            VorgangZustand::Abgelaufen => return Err(Code::KopplungAbgelaufen),
            VorgangZustand::Abgelehnt | VorgangZustand::Gekoppelt => {
                return Err(Code::KopplungAbgelehnt);
            }
        }
        if !bestaetigen {
            if let Some(v) = self.vorgaenge.get_mut(kopplung) {
                v.zustand = VorgangZustand::Abgelehnt;
            }
            return Ok(());
        }
        if anmeldung_ms <= v.seit_ms {
            return Err(Code::AnmeldungAlt);
        }
        if self.geraete.contains_key(&v.geraet) {
            return Err(Code::GeraetBekannt);
        }
        let geraet = Geraet {
            schluessel: v.schluessel,
            person: v.person,
            kopplung: Kopplung::Aktiv,
        };
        self.geraete.insert(v.geraet, geraet);
        if let Some(v) = self.vorgaenge.get_mut(kopplung) {
            v.zustand = VorgangZustand::Gekoppelt;
        }
        Ok(())
    }

    /// A human asks for an assignment to an own device (section 4.3). Returns the identifier; the signed assignment is
    /// ready for the next `abholen` of the device.
    ///
    /// # Errors
    /// `vg.nicht_gekoppelt`, `vg.widerrufen`, `vg.person_fremd`, `vg.frist`, `vg.kennungen_erschoepft`, `vg.form` (a number
    /// that cannot be signed) and the code of contract 1 for the start structure.
    pub fn ausstellen(
        &mut self,
        a: &Anforderung<'_>,
        jetzt_ms: i64,
        s: &dyn Signierer,
    ) -> Result<String, Code> {
        let Anforderung {
            person,
            geraet,
            start: start_struktur,
            pfadform,
            gueltig_ms,
        } = *a;
        self.fristen(jetzt_ms);
        let Some(g) = self.geraete.get(geraet) else {
            return Err(Code::NichtGekoppelt);
        };
        if g.kopplung != Kopplung::Aktiv {
            return Err(Code::Widerrufen);
        }
        if g.person != person {
            return Err(Code::PersonFremd);
        }
        if !(1..=LAENGSTE_GUELTIGKEIT).contains(&gueltig_ms) {
            return Err(Code::Frist);
        }
        let start_wert = Value::Object(start_struktur.clone());
        let bytes = formate::kette::kanonisch(&start_wert).map_err(|_| Code::Form)?;
        start::lesen_anfrage_nach(bytes.as_bytes(), pfadform).map_err(|f| Code::Start(f.code()))?;
        if self.zaehler >= GROESSTER_ZAEHLER {
            return Err(Code::KennungenErschoepft);
        }
        let kennung = format!("vg-{}-{}", self.laden_ms, self.zaehler + 1);
        let mut obj = Map::new();
        obj.insert("art".into(), json!("vergabe"));
        obj.insert("fassung".into(), json!(1));
        obj.insert("vergabe".into(), json!(kennung));
        obj.insert("geraet".into(), json!(geraet));
        obj.insert("person".into(), json!(person));
        obj.insert("ausgestellt_ms".into(), json!(jetzt_ms));
        obj.insert(
            "ablauf_ms".into(),
            json!(jetzt_ms.saturating_add(gueltig_ms)),
        );
        obj.insert("start".into(), start_wert);
        let nachricht = unterschreiben(obj, s).ok_or(Code::Form)?;
        let laenge = formate::kette::kanonisch(&Value::Object(nachricht.clone()))
            .map_or(usize::MAX, |b| b.len());
        if laenge > GROESSTE_NACHRICHT {
            return Err(Code::Form);
        }
        self.zaehler += 1;
        self.vergaben.insert(
            kennung.clone(),
            VergabeEintrag {
                geraet: geraet.to_owned(),
                person: person.to_owned(),
                abgeholt: false,
                abbruch: false,
                start: None,
                ende: None,
            },
        );
        self.reihen
            .entry(geraet.to_owned())
            .or_default()
            .push(Bereit {
                vergabe: kennung.clone(),
                art: Art::Vergabe,
                nachricht,
            });
        Ok(kennung)
    }

    /// A human aborts an own assignment (section 4.3, section 13 point 2).
    ///
    /// # Errors
    /// `vg.vergabe_unbekannt`, `vg.person_fremd`, `vg.bereits_beendet`, `vg.form` (cannot be signed).
    pub fn abbrechen(
        &mut self,
        person: &str,
        vergabe: &str,
        jetzt_ms: i64,
        s: &dyn Signierer,
    ) -> Result<(), Code> {
        self.fristen(jetzt_ms);
        let Some(e) = self.vergaben.get(vergabe) else {
            return Err(Code::VergabeUnbekannt);
        };
        if e.person != person {
            return Err(Code::PersonFremd);
        }
        if e.ende.is_some() {
            return Err(Code::BereitsBeendet);
        }
        self.abbruch_bereitlegen(vergabe, jetzt_ms, s)
    }

    /// Revokes a coupling (section 5): no new assignment, an abort for every assignment without end outcome, and after
    /// the last end outcome or [`WIDERRUF_FRIST`] the state `widerrufen`.
    ///
    /// # Errors
    /// `vg.nicht_gekoppelt`, `vg.person_fremd`, `vg.widerrufen` (revoked already), `vg.form` (cannot be signed).
    pub fn widerrufen(
        &mut self,
        geraet: &str,
        wer: Wer<'_>,
        jetzt_ms: i64,
        s: &dyn Signierer,
    ) -> Result<(), Code> {
        self.fristen(jetzt_ms);
        let Some(g) = self.geraete.get_mut(geraet) else {
            return Err(Code::NichtGekoppelt);
        };
        if let Wer::Person(p) = wer
            && g.person != p
        {
            return Err(Code::PersonFremd);
        }
        if g.kopplung != Kopplung::Aktiv {
            return Err(Code::Widerrufen);
        }
        g.kopplung = Kopplung::WiderrufLaeuft { seit_ms: jetzt_ms };
        let offen: Vec<String> = self
            .vergaben
            .iter()
            .filter(|(_, e)| e.geraet == geraet && e.ende.is_none() && !e.abbruch)
            .map(|(k, _)| k.clone())
            .collect();
        for k in offen {
            self.abbruch_bereitlegen(&k, jetzt_ms, s)?;
        }
        self.fristen(jetzt_ms);
        Ok(())
    }

    /// One request of a runner (section 7). The answer is the JSON value of section 4.1, bound and signed with `s` as in
    /// section 15: it carries `geraet` and `folge` of the request and `signatur`, if the request passed stage 1 and carries a
    /// valid signature of the key of its device. Every other answer goes out unsigned, so that nobody without the device key
    /// gets an answer signed for that device.
    #[must_use]
    pub fn anfrage(&mut self, bytes: &[u8], jetzt_ms: i64, s: &dyn Signierer) -> Value {
        self.fristen(jetzt_ms);
        let obj = anfrage_form(bytes);
        let bindung = obj.as_ref().and_then(|o| self.bindung(o));
        let ergebnis = match obj {
            Some(o) => self.anfrage_pruefen(&o, jetzt_ms),
            None => Err(Code::Form),
        };
        let antwort = match ergebnis {
            Ok(a) => a,
            Err(c) => ablehnung(c),
        };
        self.fristen(jetzt_ms);
        let (Some((geraet, folge)), Value::Object(a)) = (bindung, &antwort) else {
            return antwort;
        };
        antwort_binden(a.clone(), &geraet, folge, s)
            .map_or_else(|| ablehnung(Code::Form), Value::Object)
    }

    /// The device and the sequence an answer is bound to (section 15): only for a request whose signature is valid with the
    /// key of its device, whatever the answer says. The key is the one in `schluessel` for `kopplung`, the one of the waiting
    /// coupling for `kopplung_stand`, and the one of the coupled device for every other kind, also after a revocation.
    fn bindung(&self, obj: &Map<String, Value>) -> Option<(String, i64)> {
        let schluessel = match text(obj.get("art"))? {
            "kopplung" => text(obj.get("schluessel")).and_then(schluessel_lesen)?,
            "kopplung_stand" => {
                let geraet = text(obj.get("geraet"))?;
                text(obj.get("kopplung"))
                    .and_then(|k| self.vorgaenge.get(k))
                    .filter(|v| v.geraet == geraet)?
                    .schluessel
            }
            _ => self.geraete.get(text(obj.get("geraet"))?)?.schluessel,
        };
        if !signatur_gilt(obj, &schluessel) {
            return None;
        }
        Some((geraet_von(&schluessel), ganzzahl(obj.get("folge"))?))
    }

    fn anfrage_pruefen(&mut self, obj: &Map<String, Value>, jetzt_ms: i64) -> Result<Value, Code> {
        // Stage 1 (size, strict reading, kind, closed form) is done by the caller.
        // Stage 2: the version.
        if ganzzahl(obj.get("fassung")) != Some(1) {
            return Err(Code::FassungUnbekannt);
        }
        let art = text(obj.get("art")).unwrap_or_default();
        // Stage 3: code, coupling or device; it names the key of stage 4.
        let (geraet, schluessel) = self.stufe3(art, obj, jetzt_ms)?;
        // Stage 4: the signature.
        if !signatur_gilt(obj, &schluessel) {
            return Err(Code::Signatur);
        }
        // Stage 5: the time.
        let z = zeit(obj.get("zeit_ms")).ok_or(Code::Form)?;
        if z.saturating_sub(jetzt_ms).saturating_abs() > ZEIT_SPIELRAUM {
            return Err(Code::Zeit);
        }
        // Stage 6: the sequence.
        let folge = ganzzahl(obj.get("folge")).ok_or(Code::Form)?;
        if folge <= self.folgen.get(&geraet).copied().unwrap_or(0) {
            return Err(Code::Folge);
        }
        // Stage 7: the stages of the kind. A refusal changes nothing, not even the sequence.
        let antwort = match art {
            "kopplung" => self.kopplung(obj, &geraet, &schluessel, jetzt_ms),
            "kopplung_stand" => self.kopplung_stand(obj),
            "abholen" => Ok(self.abholen(&geraet)),
            _ => self.ausgang(obj, &geraet),
        }?;
        self.folgen.insert(geraet, folge);
        Ok(antwort)
    }

    fn stufe3(
        &self,
        art: &str,
        obj: &Map<String, Value>,
        jetzt_ms: i64,
    ) -> Result<(String, [u8; 32]), Code> {
        match art {
            "kopplung" => {
                let code = text(obj.get("code")).unwrap_or_default();
                let h = formate::kette::sha256_hex(code.as_bytes());
                let gut = self
                    .codes
                    .get(&h)
                    .is_some_and(|c| !c.verbraucht && jetzt_ms < c.bis_ms);
                if !gut {
                    return Err(Code::CodeUngueltig);
                }
                let schluessel = text(obj.get("schluessel"))
                    .and_then(schluessel_lesen)
                    .ok_or(Code::Form)?;
                let geraet = geraet_von(&schluessel);
                let bekannt = self.geraete.contains_key(&geraet)
                    || self.vorgaenge.values().any(|v| v.geraet == geraet);
                if bekannt {
                    return Err(Code::GeraetBekannt);
                }
                Ok((geraet, schluessel))
            }
            "kopplung_stand" => {
                let geraet = text(obj.get("geraet")).unwrap_or_default();
                let v = text(obj.get("kopplung"))
                    .and_then(|k| self.vorgaenge.get(k))
                    .filter(|v| v.geraet == geraet)
                    .ok_or(Code::NichtGekoppelt)?;
                Ok((v.geraet.clone(), v.schluessel))
            }
            _ => {
                let geraet = text(obj.get("geraet")).unwrap_or_default();
                let g = self.geraete.get(geraet).ok_or(Code::NichtGekoppelt)?;
                if g.kopplung == Kopplung::Widerrufen {
                    return Err(Code::Widerrufen);
                }
                Ok((geraet.to_owned(), g.schluessel))
            }
        }
    }

    fn kopplung(
        &mut self,
        obj: &Map<String, Value>,
        geraet: &str,
        schluessel: &[u8; 32],
        jetzt_ms: i64,
    ) -> Result<Value, Code> {
        if self.kp_zaehler >= GROESSTER_ZAEHLER {
            return Err(Code::KennungenErschoepft);
        }
        let code = text(obj.get("code")).unwrap_or_default();
        let h = formate::kette::sha256_hex(code.as_bytes());
        let Some(c) = self.codes.get_mut(&h) else {
            return Err(Code::CodeUngueltig);
        };
        c.verbraucht = true;
        let person = c.person.clone();
        self.kp_zaehler += 1;
        let kennung = format!("kp-{}", self.kp_zaehler);
        self.vorgaenge.insert(
            kennung.clone(),
            Vorgang {
                geraet: geraet.to_owned(),
                schluessel: *schluessel,
                person,
                seit_ms: jetzt_ms,
                zustand: VorgangZustand::Wartet,
            },
        );
        Ok(json!({"ok": true, "ergebnis": "wartet", "kopplung": kennung}))
    }

    fn kopplung_stand(&self, obj: &Map<String, Value>) -> Result<Value, Code> {
        let v = text(obj.get("kopplung"))
            .and_then(|k| self.vorgaenge.get(k))
            .ok_or(Code::NichtGekoppelt)?;
        match v.zustand {
            VorgangZustand::Wartet => Ok(json!({"ok": true, "ergebnis": "wartet"})),
            VorgangZustand::Gekoppelt => Ok(json!({
                "ok": true,
                "ergebnis": "gekoppelt",
                "person": v.person,
                "schluessel": schluessel_text(&self.server_schluessel),
            })),
            VorgangZustand::Abgelehnt => Err(Code::KopplungAbgelehnt),
            VorgangZustand::Abgelaufen => Err(Code::KopplungAbgelaufen),
        }
    }

    fn abholen(&mut self, geraet: &str) -> Value {
        let erste = self.reihen.get(geraet).and_then(|r| r.first()).cloned();
        let Some(b) = erste else {
            return json!({"ok": true, "ergebnis": "leer"});
        };
        if b.art == Art::Vergabe
            && let Some(e) = self.vergaben.get_mut(&b.vergabe)
        {
            e.abgeholt = true;
        }
        json!({"ok": true, "ergebnis": "nachricht", "nachricht": Value::Object(b.nachricht)})
    }

    fn ausgang(&mut self, obj: &Map<String, Value>, geraet: &str) -> Result<Value, Code> {
        let kennung = text(obj.get("vergabe")).unwrap_or_default().to_owned();
        let Some(e) = self.vergaben.get(&kennung) else {
            return Err(Code::VergabeUnbekannt);
        };
        if e.geraet != geraet {
            return Err(Code::GeraetFremd);
        }
        let mut kern = obj.clone();
        for f in ["folge", "zeit_ms", "signatur"] {
            kern.remove(f);
        }
        if e.start.as_ref() == Some(&kern) || e.ende.as_ref() == Some(&kern) {
            return Ok(json!({"ok": true, "ergebnis": "bekannt"}));
        }
        let ergebnis = text(obj.get("ergebnis")).unwrap_or_default();
        let (start_neu, ende_neu) = match ergebnis {
            "gestartet" | "abgelehnt" => {
                if e.start.is_some() || e.ende.is_some() {
                    return Err(Code::AusgangWiderspruch);
                }
                (true, ergebnis == "abgelehnt")
            }
            "beendet" => {
                if e.ende.is_some() {
                    return Err(Code::AusgangWiderspruch);
                }
                if e.start.is_none() {
                    return Err(Code::AusgangReihenfolge);
                }
                (false, true)
            }
            _ => {
                if e.ende.is_some() {
                    return Err(Code::AusgangWiderspruch);
                }
                (e.start.is_none(), true)
            }
        };
        if let Some(e) = self.vergaben.get_mut(&kennung) {
            if start_neu {
                e.start = Some(kern.clone());
            }
            if ende_neu {
                e.ende = Some(kern);
            }
        }
        if let Some(r) = self.reihen.get_mut(geraet) {
            r.retain(|b| b.vergabe != kennung || (b.art == Art::Abbrechen && !ende_neu));
        }
        Ok(json!({"ok": true, "ergebnis": "angenommen"}))
    }

    /// Readies an abort, or ends an assignment that was never fetched without a message (section 13 point 2).
    fn abbruch_bereitlegen(
        &mut self,
        vergabe: &str,
        jetzt_ms: i64,
        s: &dyn Signierer,
    ) -> Result<(), Code> {
        let Some(e) = self.vergaben.get(vergabe) else {
            return Err(Code::VergabeUnbekannt);
        };
        if e.abbruch {
            return Ok(());
        }
        let geraet = e.geraet.clone();
        if !e.abgeholt && e.start.is_none() {
            let mut ende = Map::new();
            ende.insert("art".into(), json!("ausgang"));
            ende.insert("fassung".into(), json!(1));
            ende.insert("geraet".into(), json!(geraet));
            ende.insert("vergabe".into(), json!(vergabe));
            ende.insert("ergebnis".into(), json!("abgebrochen"));
            ende.insert("code".into(), Value::Null);
            ende.insert("sitzung".into(), Value::Null);
            if let Some(e) = self.vergaben.get_mut(vergabe) {
                e.abbruch = true;
                e.start = Some(ende.clone());
                e.ende = Some(ende);
            }
            if let Some(r) = self.reihen.get_mut(&geraet) {
                r.retain(|b| b.vergabe != vergabe);
            }
            return Ok(());
        }
        let mut obj = Map::new();
        obj.insert("art".into(), json!("abbrechen"));
        obj.insert("fassung".into(), json!(1));
        obj.insert("vergabe".into(), json!(vergabe));
        obj.insert("geraet".into(), json!(geraet));
        obj.insert("ausgestellt_ms".into(), json!(jetzt_ms));
        let nachricht = unterschreiben(obj, s).ok_or(Code::Form)?;
        if let Some(e) = self.vergaben.get_mut(vergabe) {
            e.abbruch = true;
        }
        // The runner has seen the assignment already; the abort comes next, not the assignment again.
        let reihe = self.reihen.entry(geraet).or_default();
        reihe.retain(|b| !(b.vergabe == vergabe && b.art == Art::Vergabe));
        reihe.push(Bereit {
            vergabe: vergabe.to_owned(),
            art: Art::Abbrechen,
            nachricht,
        });
        Ok(())
    }

    /// The deadlines, at the start of every event: waiting couplings expire, a running revocation ends.
    fn fristen(&mut self, jetzt_ms: i64) {
        for v in self.vorgaenge.values_mut() {
            if v.zustand == VorgangZustand::Wartet
                && jetzt_ms >= v.seit_ms.saturating_add(KOPPLUNG_FRIST)
            {
                v.zustand = VorgangZustand::Abgelaufen;
            }
        }
        let vergaben = &self.vergaben;
        for (kennung, g) in &mut self.geraete {
            if let Kopplung::WiderrufLaeuft { seit_ms } = g.kopplung {
                let offen = vergaben
                    .values()
                    .any(|e| e.geraet == *kennung && e.ende.is_none());
                if !offen || jetzt_ms >= seit_ms.saturating_add(WIDERRUF_FRIST) {
                    g.kopplung = Kopplung::Widerrufen;
                }
            }
        }
    }
}

const FELDER_KOPPLUNG: [&str; 7] = [
    "art",
    "fassung",
    "code",
    "schluessel",
    "folge",
    "zeit_ms",
    "signatur",
];
const FELDER_KOPPLUNG_STAND: [&str; 7] = [
    "art", "fassung", "kopplung", "geraet", "folge", "zeit_ms", "signatur",
];
const FELDER_ABHOLEN: [&str; 6] = ["art", "fassung", "geraet", "folge", "zeit_ms", "signatur"];
const FELDER_AUSGANG: [&str; 10] = [
    "art", "fassung", "geraet", "vergabe", "ergebnis", "code", "sitzung", "folge", "zeit_ms",
    "signatur",
];

/// The refusal with `c` in the form of section 4.1, before the binding of section 15.
fn ablehnung(c: Code) -> Value {
    json!({"ok": false, "code": c.code(), "grund": c.grund()})
}

/// Stage 1 of a request: the object of a known kind in its closed form, or `None`.
fn anfrage_form(bytes: &[u8]) -> Option<Map<String, Value>> {
    if bytes.len() > GROESSTE_NACHRICHT {
        return None;
    }
    let wert = lies_streng(bytes)?;
    if !zahlen_sicher(&wert) {
        return None;
    }
    let Value::Object(obj) = wert else {
        return None;
    };
    let geraet_gut = || text(obj.get("geraet")).is_some_and(|g| ist_hex(g, 64));
    let art_gut = match text(obj.get("art"))? {
        "kopplung" => {
            felder_genau(&obj, &FELDER_KOPPLUNG)
                && text(obj.get("code")).is_some_and(ist_kopplungscode)
                && text(obj.get("schluessel"))
                    .and_then(schluessel_lesen)
                    .is_some()
        }
        "kopplung_stand" => {
            felder_genau(&obj, &FELDER_KOPPLUNG_STAND)
                && text(obj.get("kopplung")).is_some_and(ist_kopplung)
                && geraet_gut()
        }
        "abholen" => felder_genau(&obj, &FELDER_ABHOLEN) && geraet_gut(),
        "ausgang" => felder_genau(&obj, &FELDER_AUSGANG) && geraet_gut() && ausgang_gut(&obj),
        _ => false,
    };
    let gemeinsam = ganzzahl(obj.get("fassung")).is_some()
        && ganzzahl(obj.get("folge")).is_some_and(|f| f >= 1)
        && zeit(obj.get("zeit_ms")).is_some()
        && text(obj.get("signatur")).and_then(signatur_lesen).is_some();
    (art_gut && gemeinsam).then_some(obj)
}

/// The fields of an outcome (section 4.2): `ergebnis` known, `code` text or null, `sitzung` in form or null, and the
/// pairs of `gestartet` and `abgelehnt`.
fn ausgang_gut(obj: &Map<String, Value>) -> bool {
    let code = match obj.get("code") {
        Some(Value::Null) => None,
        Some(Value::String(c)) if (1..=128).contains(&c.len()) && c.is_ascii() => Some(c.as_str()),
        _ => return false,
    };
    let sitzung = match obj.get("sitzung") {
        Some(Value::Null) => None,
        Some(Value::String(s)) if ist_sitzung(s) => Some(s.as_str()),
        _ => return false,
    };
    if !text(obj.get("vergabe")).is_some_and(ist_vergabe) {
        return false;
    }
    match text(obj.get("ergebnis")) {
        Some("gestartet") => sitzung.is_some() && code.is_none(),
        Some("abgelehnt") => code.is_some() && sitzung.is_none(),
        Some("beendet" | "abgebrochen") => true,
        _ => false,
    }
}

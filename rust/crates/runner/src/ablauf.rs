//! The core of the runner (contract `runner`, sections 3.2 and 4 to 8): one message of the assignment point, the list of the
//! service, the outcomes to the assignment point. Network, clock, service, state folder and chain are traits, so that the cases run
//! without any of them; the real ones are in [`crate::netz`], [`crate::dienstweg`] and [`crate::ablage`].

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use vergabe::empfang::{
    Ausgang, DienstAntwort, Empfang, Lage, RunnerCode, abgelehnt, ausgang_nach_dienst, empfangen,
};
use vergabe::form::{
    AntwortFehler, Signierer, antwort_pruefen, lies_streng, text, unterschreiben, zeit,
};

use crate::codes::Code;
use crate::rahmen::Sitzung;
use crate::zustand::{Bestand, Eintrag, Offen};

/// How long a seen assignment stays in the list after `ablauf_ms` (contract `runner`, section 5.2).
pub const AUFBEWAHREN_MS: i64 = 86_400_000;

/// The clock of the runner.
pub trait Uhr {
    /// The time in ms since 1970.
    fn jetzt_ms(&self) -> i64;
}

/// The way to the assignment point: one request, one answer (contract vergabe, section 4).
pub trait Transport {
    /// Sends the bytes of one request and returns the bytes of the answer.
    ///
    /// # Errors
    /// [`Netzfehler`] when there is no answer; nothing is known then.
    fn senden(&mut self, anfrage: &[u8]) -> Result<Vec<u8>, Netzfehler>;
}

/// No answer of the assignment point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Netzfehler;

/// The way to the core service (contract `dienst`, DI12).
pub trait DienstKanal {
    /// `Starten` with the start structure, unchanged; the answer of the service.
    ///
    /// # Errors
    /// [`KanalFehler`].
    fn starten(&mut self, start: &Map<String, Value>) -> Result<DienstAntwort, KanalFehler>;
    /// `Beenden` for one session.
    ///
    /// # Errors
    /// [`KanalFehler`].
    fn beenden(&mut self, sitzung: &str) -> Result<(), KanalFehler>;
    /// The current list of sessions.
    ///
    /// # Errors
    /// [`KanalFehler`].
    fn liste(&mut self) -> Result<Vec<Sitzung>, KanalFehler>;
    /// The start identifier of the service in the last answer or list that this way read (contract `runner`, addendum 16.12.2026,
    /// section 14): 16 random bytes as hex, new at every start of the service. `None` if that frame carried none. A way that does
    /// not know the identifier keeps this default.
    fn start_kennung(&self) -> Option<String> {
        None
    }
}

/// A failure on the way to the service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KanalFehler {
    /// Nothing reached the service: no connection or the event was not written.
    NichtErreicht,
    /// The event was written, but no answer came: whether a session started is not known.
    OhneAntwort,
}

/// A failed write or read of the state folder or the chain; the caller maps it to its exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ablagefehler;

/// The state folder.
pub trait Ablage {
    /// Writes `kopplung.json` and `vergaben.jsonl` so that a crash leaves the old or the new content.
    ///
    /// # Errors
    /// [`Ablagefehler`] when a file cannot be written.
    fn sichern(&mut self, bestand: &Bestand) -> Result<(), Ablagefehler>;
}

/// The chain of contract 5 for the lines `runner.vergabe`.
pub trait Protokoll {
    /// Whether a line can be written at all (source and folder); asked before a start.
    fn bereit(&mut self, zeit_ms: i64) -> bool;
    /// Writes one line with `sync`.
    ///
    /// # Errors
    /// [`Ablagefehler`] when the line is not written.
    fn zeile(&mut self, zeile: &Value, zeit_ms: i64) -> Result<(), Ablagefehler>;
}

/// The collaborators of one step.
pub struct Welt<'a> {
    /// The clock.
    pub uhr: &'a dyn Uhr,
    /// The way to the assignment point.
    pub server: &'a mut dyn Transport,
    /// The way to the service.
    pub dienst: &'a mut dyn DienstKanal,
    /// The state folder.
    pub ablage: &'a mut dyn Ablage,
    /// The chain.
    pub protokoll: &'a mut dyn Protokoll,
}

/// Why the main loop ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ende {
    /// The state folder cannot be written (`runner.zustand`, exit 74).
    Zustand,
    /// The assignment point revoked the coupling (`vg.widerrufen`, exit 77).
    Widerrufen,
}

/// What one fetch brought.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Abholung {
    /// Nothing was ready.
    Leer,
    /// A message was ready and is handled.
    Nachricht,
    /// A message was refused without an outcome; the assignment point will offer it again, so the loop waits a little.
    OhneAusgang,
    /// No answer, or an answer out of form: wait and try again.
    Netz,
    /// An answer without valid signature of the assignment point, or bound to another device or another request
    /// (`runner.antwort`, contract vergabe, section 15). It had no effect: wait and try again.
    Antwort,
}

/// What sending the open outcomes brought.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesendet {
    /// Every open outcome is taken.
    Alle,
    /// No answer, or one out of form or with `vg.zeit` or `vg.folge`: the outcome and the rest wait.
    Netz,
    /// An answer that failed the check of contract vergabe, section 15 (`runner.antwort`): it struck no outcome, and the
    /// outcome and the rest wait.
    Antwort,
}

/// The line `runner.vergabe` of the chain (contract `runner`, section 6), as the writer of contract 5 takes it (`aktionsname`
/// and `ergebnis` as texts).
#[must_use]
pub fn zeile(
    vergabe: Option<&str>,
    ergebnis: &str,
    code: Option<&str>,
    sitzung: Option<&str>,
    start_sha256: Option<&str>,
) -> Value {
    json!({
        "aktionsname": "runner.vergabe",
        "ergebnis": ergebnis,
        "vergabe": vergabe,
        "code": code,
        "sitzung": sitzung,
        "start_sha256": start_sha256,
    })
}

/// The runner: its state, its key and whether the service answered last time.
pub struct Runner {
    bestand: Bestand,
    schluessel: Box<dyn Signierer>,
    dienst_verbunden: bool,
    /// The start identifier of the service in the last list (`None`: that list carried none, or no list came yet).
    aktuell: Option<String>,
    /// Assignments with a session but without a start identifier of the service, for which the connection to the service was
    /// lost after the start (contract `runner`, addendum 16.12.2026, section 14: such a session counts as foreign). Not stored.
    getrennt: BTreeSet<String>,
}

impl Runner {
    /// A runner with its state and its device key. The service counts as not connected until a list came.
    #[must_use]
    pub fn neu(bestand: Bestand, schluessel: Box<dyn Signierer>) -> Runner {
        Runner {
            bestand,
            schluessel,
            dienst_verbunden: false,
            aktuell: None,
            getrennt: BTreeSet::new(),
        }
    }

    /// The state, for `stand` and the tests.
    #[must_use]
    pub fn bestand(&self) -> &Bestand {
        &self.bestand
    }

    /// Whether the last call to the service reached it.
    #[must_use]
    pub fn dienst_verbunden(&self) -> bool {
        self.dienst_verbunden
    }

    /// One turn of the main loop (section 3.2, steps 6 to 9): the list of the service, the open outcomes, one fetch.
    ///
    /// # Errors
    /// [`Ende`].
    pub fn schritt(&mut self, w: &mut Welt<'_>) -> Result<Abholung, Ende> {
        if let Ok(l) = w.dienst.liste() {
            let start = w.dienst.start_kennung();
            self.liste_mit_start(w, &l, start.as_deref())?;
        } else {
            self.dienst_verbunden = false;
            self.getrennt_vermerken();
        }
        match self.ausgaenge_senden(w)? {
            Gesendet::Alle => {}
            Gesendet::Netz => return Ok(Abholung::Netz),
            Gesendet::Antwort => return Ok(Abholung::Antwort),
        }
        self.aufraeumen(w)?;
        // Step 4: no assignment while the service is not connected.
        if !self.dienst_verbunden {
            return Ok(Abholung::Leer);
        }
        self.abholen(w)
    }

    /// The next `folge`, written to the state folder before the request goes out (section 4.1).
    fn folge(&mut self, w: &mut Welt<'_>) -> Result<i64, Ende> {
        self.bestand.kopplung.folge = self.bestand.kopplung.folge.saturating_add(1);
        w.ablage.sichern(&self.bestand).map_err(|_| Ende::Zustand)?;
        Ok(self.bestand.kopplung.folge)
    }

    /// The answer to the request with `folge`, checked before any effect (contract vergabe, section 15): signed with the key
    /// of the assignment point from the coupling, bound to this device and to `folge`.
    fn antwort(&self, roh: &[u8], folge: i64) -> Result<Map<String, Value>, AntwortFehler> {
        let k = &self.bestand.kopplung;
        antwort_pruefen(roh, &k.geraet, folge, &k.server_schluessel)
    }

    fn signiert(&self, obj: Value) -> Option<Vec<u8>> {
        let Value::Object(o) = obj else {
            return None;
        };
        let s = unterschreiben(o, self.schluessel.as_ref())?;
        formate::kette::kanonisch(&Value::Object(s))
            .ok()
            .map(String::into_bytes)
    }

    /// `abholen` and the handling of the message (section 4.1). The message comes inside the answer; the whole answer is read
    /// strictly and checked first (contract vergabe, section 15), and the message is checked on its canonical bytes, over which
    /// its own signature runs. An answer that fails the check has no effect, not even `vg.widerrufen`.
    ///
    /// # Errors
    /// [`Ende`].
    pub fn abholen(&mut self, w: &mut Welt<'_>) -> Result<Abholung, Ende> {
        let folge = self.folge(w)?;
        let anfrage = json!({
            "art": "abholen",
            "fassung": 1,
            "geraet": self.bestand.kopplung.geraet,
            "folge": folge,
            "zeit_ms": w.uhr.jetzt_ms(),
        });
        let Some(bytes) = self.signiert(anfrage) else {
            return Ok(Abholung::Netz);
        };
        let Ok(roh) = w.server.senden(&bytes) else {
            return Ok(Abholung::Netz);
        };
        let antwort = match self.antwort(&roh, folge) {
            Ok(a) => a,
            Err(AntwortFehler::Form) => return Ok(Abholung::Netz),
            Err(_) => return Ok(Abholung::Antwort),
        };
        match (antwort.get("ok"), text(antwort.get("ergebnis"))) {
            (Some(Value::Bool(true)), Some("leer")) => Ok(Abholung::Leer),
            (Some(Value::Bool(true)), Some("nachricht")) => {
                let Some(n) = antwort.get("nachricht") else {
                    return Ok(Abholung::Netz);
                };
                let Ok(kanon) = formate::kette::kanonisch(n) else {
                    return Ok(Abholung::Netz);
                };
                let vorher = self.bestand.offen.len();
                self.nachricht(w, kanon.as_bytes())?;
                Ok(if self.bestand.offen.len() > vorher {
                    Abholung::Nachricht
                } else {
                    Abholung::OhneAusgang
                })
            }
            (Some(Value::Bool(false)), _) if text(antwort.get("code")) == Some("vg.widerrufen") => {
                Err(Ende::Widerrufen)
            }
            _ => Ok(Abholung::Netz),
        }
    }

    /// One message of the assignment point (section 4.2): the check of the crate vergabe, then the state, the line, the start at
    /// the service and the outcome.
    ///
    /// # Errors
    /// [`Ende`].
    pub fn nachricht(&mut self, w: &mut Welt<'_>, bytes: &[u8]) -> Result<(), Ende> {
        let jetzt = w.uhr.jetzt_ms();
        let lage = Lage {
            uhr_ms: jetzt,
            person: self.bestand.kopplung.person.clone(),
            geraet: self.bestand.kopplung.geraet.clone(),
            server_schluessel: self.bestand.kopplung.server_schluessel,
            gesehen: self.bestand.vergaben.keys().cloned().collect(),
            dienst_verbunden: self.dienst_verbunden,
        };
        match empfangen(&lage, bytes) {
            Empfang::Starten { vergabe, start } => {
                self.starten(w, &vergabe, &start, ablauf(bytes, jetzt))
            }
            Empfang::Abbrechen { vergabe } => self.abbrechen(w, &vergabe),
            Empfang::Abgelehnt {
                code,
                vergabe,
                ausgang,
            } => self.ablehnen(w, code, vergabe.as_deref(), ausgang, ablauf(bytes, jetzt)),
        }
    }

    fn ablehnen(
        &mut self,
        w: &mut Welt<'_>,
        code: RunnerCode,
        vergabe: Option<&str>,
        ausgang: bool,
        ablauf_ms: i64,
    ) -> Result<(), Ende> {
        let jetzt = w.uhr.jetzt_ms();
        // A seen assignment never gets a second outcome: the first one stands at the assignment point.
        let neu = vergabe.is_some_and(|v| !self.bestand.vergaben.contains_key(v));
        if let (Some(v), true) = (vergabe, ausgang && neu) {
            self.bestand.vergaben.insert(
                v.to_owned(),
                Eintrag {
                    ablauf_ms,
                    ..Eintrag::default()
                },
            );
            self.ergebnis(w, v, abgelehnt(code.code()))
        } else {
            // No outcome: only the line; stages 1 to 3 without the identifier (section 6).
            let _ = w.protokoll.zeile(
                &zeile(vergabe, "abgelehnt", Some(code.code()), None, None),
                jetzt,
            );
            Ok(())
        }
    }

    fn starten(
        &mut self,
        w: &mut Welt<'_>,
        vergabe: &str,
        start: &Map<String, Value>,
        ablauf_ms: i64,
    ) -> Result<(), Ende> {
        let jetzt = w.uhr.jetzt_ms();
        let sha = formate::kette::kanonisch(&Value::Object(start.clone()))
            .ok()
            .map(|k| formate::kette::sha256_hex(k.as_bytes()));
        self.bestand.vergaben.insert(
            vergabe.to_owned(),
            Eintrag {
                ablauf_ms,
                start_sha256: sha,
                ..Eintrag::default()
            },
        );
        // Fail closed: the assignment counts as seen before anything starts (section 5.2).
        if w.ablage.sichern(&self.bestand).is_err() {
            return self.ergebnis(w, vergabe, abgelehnt(Code::Zustand.code()));
        }
        if !w.protokoll.bereit(jetzt) {
            return self.ergebnis(w, vergabe, abgelehnt(Code::Protokoll.code()));
        }
        let antwort = match w.dienst.starten(start) {
            Ok(a) => a,
            Err(KanalFehler::NichtErreicht) => {
                self.dienst_verbunden = false;
                self.getrennt_vermerken();
                DienstAntwort::Ablehnung(Code::DienstFehlt.code().to_owned())
            }
            // Whether a session runs is not known, and no list of the service names the assignment of a session: the start is
            // unclear. The outcome says so instead of `abgebrochen`, which would end the assignment at the assignment point while a
            // session may run (contract `runner`, addendum 17.12.2026, section 15).
            Err(KanalFehler::OhneAntwort) => {
                self.dienst_verbunden = false;
                self.getrennt_vermerken();
                return self.ergebnis(w, vergabe, abgelehnt(Code::StartUnklar.code()));
            }
        };
        let neu = match &antwort {
            DienstAntwort::Gestartet(s) => Some(s.clone()),
            DienstAntwort::Ablehnung(_) => None,
        };
        if let DienstAntwort::Gestartet(s) = &antwort
            && let Some(e) = self.bestand.vergaben.get_mut(vergabe)
        {
            e.sitzung = Some(s.clone());
        }
        // The start identifier of the service belongs to the session from here on (addendum 16.12.2026, section 14).
        if let DienstAntwort::Gestartet(_) = &antwort
            && let Some(k) = w.dienst.start_kennung()
        {
            self.bestand.dienst_start.insert(vergabe.to_owned(), k);
        }
        let gesichert = self.ergebnis(w, vergabe, ausgang_nach_dienst(&antwort));
        // The state folder failed after `Gestartet`: no runner would know the session after the stop. It ends again; after a new
        // start the assignment has neither outcome nor session and gets `runner.start_unklar` (section 15).
        if let (Err(_), Some(s)) = (&gesichert, neu) {
            let _ = w.dienst.beenden(&s);
        }
        gesichert
    }

    fn abbrechen(&mut self, w: &mut Welt<'_>, vergabe: &str) -> Result<(), Ende> {
        let Some(e) = self.bestand.vergaben.get(vergabe) else {
            return Ok(());
        };
        if e.ende.is_some() || e.abbruch {
            return Ok(());
        }
        match e.sitzung.clone() {
            Some(s) => {
                if let Some(e) = self.bestand.vergaben.get_mut(vergabe) {
                    e.abbruch = true;
                }
                w.ablage.sichern(&self.bestand).map_err(|_| Ende::Zustand)?;
                // The outcome comes with the list that shows the session as ended (section 3.2, step 9). A foreign session is not
                // ended: it belongs to another start of the service (addendum 16.12.2026, section 14); the next list reports it.
                if !self.fremd(vergabe) {
                    let _ = w.dienst.beenden(&s);
                }
                Ok(())
            }
            // Seen, without start outcome and without session: `Starten` may have reached the service (section 15).
            None if e.start.is_none() => {
                self.ergebnis(w, vergabe, abgelehnt(Code::StartUnklar.code()))
            }
            None => Ok(()),
        }
    }

    /// The list of the service (section 3.2 step 8 and section 8): ended sessions give `beendet` or `abgebrochen`, sessions
    /// no longer in the list give `beendet` with `runner.dienst_weg`, an assignment without start outcome and without session gives
    /// `abgelehnt` with `runner.start_unklar` (addendum 17.12.2026, section 15; before: `abgebrochen`).
    ///
    /// # Errors
    /// [`Ende`].
    pub fn liste(&mut self, w: &mut Welt<'_>, sitzungen: &[Sitzung]) -> Result<(), Ende> {
        self.liste_mit_start(w, sitzungen, None)
    }

    /// [`Runner::liste`] with the start identifier of the service that the list carried (`None`: it carried none). A session
    /// is foreign (addendum 16.12.2026, section 14) when its stored identifier differs from the one of the list or the list has
    /// none, or when it has no stored identifier and the connection to the service was lost since its start. A foreign session
    /// gives `beendet` with `runner.dienst_weg`, as a session that is no longer in the list.
    ///
    /// # Errors
    /// [`Ende`].
    pub fn liste_mit_start(
        &mut self,
        w: &mut Welt<'_>,
        sitzungen: &[Sitzung],
        start: Option<&str>,
    ) -> Result<(), Ende> {
        // A list came, so the service is connected.
        self.dienst_verbunden = true;
        self.aktuell = start.map(str::to_owned);
        let kennungen: Vec<String> = self
            .bestand
            .vergaben
            .iter()
            .filter(|(_, e)| e.ende.is_none())
            .map(|(k, _)| k.clone())
            .collect();
        for k in kennungen {
            let Some(e) = self.bestand.vergaben.get(&k).cloned() else {
                continue;
            };
            let ausgang = match &e.sitzung {
                // The assignment was saved as seen before `Starten` went out; without outcome and session nothing says that no
                // session started. Without an assignment of sessions to assignments in the list it stays unclear (section 15).
                None if e.start.is_none() => Some(abgelehnt(Code::StartUnklar.code())),
                None => None,
                Some(s) if self.fremd(&k) => Some(Ausgang {
                    ergebnis: "beendet",
                    code: Some(Code::DienstWeg.code().to_owned()),
                    sitzung: Some(s.clone()),
                }),
                Some(s) => match sitzungen.iter().find(|x| &x.id == s) {
                    Some(x) if x.laeuft => None,
                    Some(x) => Some(Ausgang {
                        ergebnis: if e.abbruch { "abgebrochen" } else { "beendet" },
                        code: e.abbruch_code.clone().or_else(|| x.code.clone()),
                        sitzung: Some(s.clone()),
                    }),
                    None => Some(Ausgang {
                        ergebnis: "beendet",
                        code: Some(Code::DienstWeg.code().to_owned()),
                        sitzung: Some(s.clone()),
                    }),
                },
            };
            if let Some(a) = ausgang {
                self.ergebnis(w, &k, a)?;
            }
        }
        Ok(())
    }

    /// Records one outcome: the state, then the line with `sync`, then the outcome into the queue to the assignment point
    /// (section 6). A failed line turns a refusal into `runner.protokoll`; after `gestartet` it ends the session again.
    fn ergebnis(&mut self, w: &mut Welt<'_>, vergabe: &str, mut a: Ausgang) -> Result<(), Ende> {
        let jetzt = w.uhr.jetzt_ms();
        let sha = self
            .bestand
            .vergaben
            .get(vergabe)
            .and_then(|e| e.start_sha256.clone());
        let z = zeile(
            Some(vergabe),
            a.ergebnis,
            a.code.as_deref(),
            a.sitzung.as_deref(),
            sha.as_deref(),
        );
        let mut beenden = None;
        if w.protokoll.zeile(&z, jetzt).is_err() {
            match a.ergebnis {
                "abgelehnt" => a.code = Some(Code::Protokoll.code().to_owned()),
                "gestartet" => {
                    beenden.clone_from(&a.sitzung);
                }
                _ => {}
            }
        }
        if let Some(e) = self.bestand.vergaben.get_mut(vergabe) {
            match a.ergebnis {
                "gestartet" => e.start = Some("gestartet"),
                "abgelehnt" => {
                    e.start = Some("abgelehnt");
                    e.ende = Some("abgelehnt");
                }
                ende => {
                    if e.start.is_none() {
                        e.start = Some(ende_wort(ende));
                    }
                    e.ende = Some(ende_wort(ende));
                }
            }
            if beenden.is_some() {
                e.abbruch = true;
                e.abbruch_code = Some(Code::Protokoll.code().to_owned());
            }
        }
        let nr = self.bestand.naechste_nr();
        self.bestand.offen.push(Offen {
            nr,
            vergabe: vergabe.to_owned(),
            ausgang: a,
        });
        w.ablage.sichern(&self.bestand).map_err(|_| Ende::Zustand)?;
        if let Some(s) = beenden {
            let _ = w.dienst.beenden(&s);
        }
        Ok(())
    }

    /// Sends the open outcomes in their order (section 4.1). Each answer is checked before it strikes an outcome (contract
    /// vergabe, section 15); an answer that fails the check strikes none, and the outcome waits for the next turn.
    ///
    /// # Errors
    /// [`Ende`].
    pub fn ausgaenge_senden(&mut self, w: &mut Welt<'_>) -> Result<Gesendet, Ende> {
        while let Some(o) = self.bestand.offen.first().cloned() {
            let folge = self.folge(w)?;
            let anfrage = json!({
                "art": "ausgang",
                "fassung": 1,
                "geraet": self.bestand.kopplung.geraet,
                "vergabe": o.vergabe,
                "ergebnis": o.ausgang.ergebnis,
                "code": o.ausgang.code,
                "sitzung": o.ausgang.sitzung,
                "folge": folge,
                "zeit_ms": w.uhr.jetzt_ms(),
            });
            let Some(bytes) = self.signiert(anfrage) else {
                return Ok(Gesendet::Netz);
            };
            let Ok(roh) = w.server.senden(&bytes) else {
                return Ok(Gesendet::Netz);
            };
            let antwort = match self.antwort(&roh, folge) {
                Ok(a) => a,
                Err(AntwortFehler::Form) => return Ok(Gesendet::Netz),
                Err(_) => return Ok(Gesendet::Antwort),
            };
            match (antwort.get("ok"), text(antwort.get("code"))) {
                (Some(Value::Bool(false)), Some("vg.widerrufen")) => return Err(Ende::Widerrufen),
                // The clock or the sequence: the same outcome again later.
                (Some(Value::Bool(false)), Some("vg.zeit" | "vg.folge")) => {
                    return Ok(Gesendet::Netz);
                }
                // Taken, or a refusal that does not get better by sending again: the outcome leaves the queue (section 4.1,
                // supplement of 16.12.2026).
                (Some(Value::Bool(true)), _) | (Some(Value::Bool(false)), Some(_)) => {}
                _ => return Ok(Gesendet::Netz),
            }
            self.bestand.offen.retain(|x| x.nr != o.nr);
            w.ablage.sichern(&self.bestand).map_err(|_| Ende::Zustand)?;
        }
        Ok(Gesendet::Alle)
    }

    /// Whether the session of an assignment is foreign (contract `runner`, addendum 16.12.2026, section 14). With a stored start
    /// identifier of the service it is foreign when the last list carried another one or none. Without one it is foreign when the
    /// connection to the service was lost since its start, because then nothing says that it is still the same start of the
    /// service. An assignment without a session is never foreign.
    fn fremd(&self, vergabe: &str) -> bool {
        match (
            self.bestand.dienst_start.get(vergabe),
            self.aktuell.as_deref(),
        ) {
            (Some(gespeichert), Some(jetzt)) => gespeichert != jetzt,
            (Some(_), None) => true,
            (None, _) => self.getrennt.contains(vergabe),
        }
    }

    /// The connection to the service is lost: every open session without a stored start identifier counts as foreign from now on.
    fn getrennt_vermerken(&mut self) {
        for (k, e) in &self.bestand.vergaben {
            if e.ende.is_none() && e.sitzung.is_some() && !self.bestand.dienst_start.contains_key(k)
            {
                self.getrennt.insert(k.clone());
            }
        }
    }

    /// Removes assignments with end outcome and without open outcome after `ablauf_ms` plus 24 h (section 5.2).
    fn aufraeumen(&mut self, w: &mut Welt<'_>) -> Result<(), Ende> {
        let jetzt = w.uhr.jetzt_ms();
        let offen: Vec<String> = self
            .bestand
            .offen
            .iter()
            .map(|o| o.vergabe.clone())
            .collect();
        let vorher = self.bestand.vergaben.len();
        self.bestand.vergaben.retain(|k, e| {
            e.ende.is_none()
                || offen.contains(k)
                || jetzt <= e.ablauf_ms.saturating_add(AUFBEWAHREN_MS)
        });
        if self.bestand.vergaben.len() != vorher {
            let vergaben = &self.bestand.vergaben;
            self.bestand
                .dienst_start
                .retain(|k, _| vergaben.contains_key(k));
            self.getrennt.retain(|k| vergaben.contains_key(k));
            w.ablage.sichern(&self.bestand).map_err(|_| Ende::Zustand)?;
        }
        Ok(())
    }
}

fn ende_wort(ende: &str) -> &'static str {
    if ende == "beendet" {
        "beendet"
    } else {
        "abgebrochen"
    }
}

/// `ablauf_ms` of a message, or the clock when it is not readable.
fn ablauf(bytes: &[u8], jetzt: i64) -> i64 {
    lies_streng(bytes)
        .and_then(|v| zeit(v.get("ablauf_ms")))
        .unwrap_or(jetzt)
}

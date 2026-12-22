//! The start of a worker by its orchestrator (contract `dienst`, Nachtrag 28.11.2026 "Worker-Start durch den Orchestrator (Stufe 2)").
//!
//! A valid request of the run of an orchestrator (`meldung.rs`, after `laeuft`) goes to the authority as `worker.anfordern`; after
//! `frei` the service builds the start structure of the worker from the one of the orchestrator and starts it through the whole way
//! of `Starten` (DI12 point 3). Every start with `lauf.stelle` has two steps: after the checks and the folder the service asks the
//! authority `sitzung.starten` with the bytes of the start file, and `lauf` starts only after the answer.
//!
//! SECURITY, fail closed: the orchestrator is the session of the run the line came through, never a value of the line; a failure of
//! the authority is never `frei` and starts nothing; `frei` skips no check of `Starten`; a start never runs without the answer of the
//! authority. Who may request and what a worker may inherit is decided by the authority (its rules); this module adds no rule.

#[cfg(unix)]
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use start::Startanfrage;

use crate::dienst::Dienst;
use crate::sitzung::Sitzung;
use crate::starten::{Abgelehnt, meta_von, startdatei_inhalt_git, text_zu};
use crate::startkennung::Ausgang;
use crate::stelle::{Anforderung, Auftrag, Fehlschlag, Fuer};

/// Who gets the answer of a start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ziel {
    /// A viewer: `Gestartet` or `Ablehnung` (DI12 point 3), with the start identifier of the event, if it carried one
    /// (Nachtrag 29.11.2026, `startkennung.rs`).
    Betrachter(u64, Option<String>),
    /// The run of the orchestrator with this identifier: `frei <sitzung>` or `abgelehnt <code>` on its report path.
    Meldung(String),
}

/// A start between `sitzung.starten` and the answer of the authority: the folder and the start file exist, the identifier is taken,
/// `lauf` has not started.
#[derive(Debug)]
pub(crate) struct Wartestart {
    pub(crate) ziel: Ziel,
    pub(crate) n: usize,
    pub(crate) kennung: String,
    pub(crate) ordner: PathBuf,
    pub(crate) datei: PathBuf,
    pub(crate) anfrage: Startanfrage,
    pub(crate) start: Value,
    pub(crate) worker: Option<(String, String)>,
    pub(crate) alt: Option<String>,
    /// The note of the fallback of a start by the human (Nachtrag "Modellwahl beim Start", point 3), for the list.
    pub(crate) rueckfall: Option<crate::rueckfall::Hinweis>,
    /// The field `git` of the start file, only when step 6g of `lauf` runs (OPEN 62; `git_feld.rs`).
    pub(crate) git: Option<crate::git_feld::GitFeld>,
}

/// The deadline of the answer to a worker start (Nachtrag "Modellwahl beim Start", point 2; contract 1, "Frist des Dienstes fuer einen
/// Worker-Start", decision of the orchestrator, 28.11.2026): from the start of the child to `laeuft` or a code line. Only the test build may
/// set a shorter one (`lauf.start_frist_ms`).
pub(crate) const START_FRIST: Duration = Duration::from_secs(330);
/// The answer `abgelehnt start_frist`: no line within [`START_FRIST`].
pub(crate) const START_FRIST_GRUND: &str = "start_frist";

/// The answer to the orchestrator of a worker that ends before its answer was given (Nachtrag "Modellwahl beim Start", point 2):
/// `frei <sitzung>` when `laeuft` came (also read only at the end), `abgelehnt <grund>` with the reason of the code line unchanged
/// (also `lauf.meldung_ungueltig` for a line out of form), and `abgelehnt start_frist` without either line: none can come any more.
/// `None` when the session is no such worker or the answer was given.
pub(crate) fn antwort_am_ende(s: &mut Sitzung, laeuft: bool) -> Option<(String, Vec<u8>)> {
    let (orchestrator, _) = s.antwort_an.take()?;
    let zeile = match (laeuft, s.sid.as_deref(), s.grund.as_deref()) {
        (true, Some(sid), _) => format!("frei {sid}\n").into_bytes(),
        (_, _, Some(grund)) => abgelehnt_zeile(grund),
        _ => abgelehnt_zeile(START_FRIST_GRUND),
    };
    Some((orchestrator, zeile))
}

/// The reason of a refusal by the authority.
pub(crate) const STELLE_ABGELEHNT: &str = crate::stelle::ABGELEHNT;
/// The longest code of an answer line to the run (the form of the report, `[a-z0-9_.]` with 1 to 64 characters).
const CODE_MAX: usize = 64;

/// The answer line `abgelehnt <code>` to the run: the code of the refusal (the code of the stage of the crate `start`, of the
/// authority, or the reason of the service). A code out of the form of the report becomes `stelle_antwort_ungueltig`.
pub(crate) fn abgelehnt_zeile(code: &str) -> Vec<u8> {
    let gut = (1..=CODE_MAX).contains(&code.len())
        && code
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.'));
    let code = if gut {
        code
    } else {
        crate::stelle::ANTWORT_UNGUELTIG
    };
    format!("abgelehnt {code}\n").into_bytes()
}

/// The refusal of a start for a failure of the authority: `stelle_abgelehnt` with the code of the authority, or the reason of the
/// service (`stelle_nicht_erreichbar`, `stelle_antwort_ungueltig`).
pub(crate) fn abgelehnt_von(f: Fehlschlag) -> Abgelehnt {
    match f {
        Fehlschlag::Stelle(code) => Abgelehnt {
            grund: STELLE_ABGELEHNT.to_owned(),
            code,
            text: text_zu(STELLE_ABGELEHNT).to_owned(),
        },
        Fehlschlag::Dienst(grund) => Abgelehnt::fest(grund),
    }
}

/// `route` and `kunde` of the start structure of an orchestrator: a text, and a text or `null`.
fn route_und_kunde(start: &Value) -> Option<(String, Option<String>)> {
    let route = start.get("route")?.as_str()?.to_owned();
    let kunde = match start.get("kunde")? {
        Value::Null => None,
        Value::String(k) => Some(k.clone()),
        _ => return None,
    };
    Some((route, kunde))
}

/// The start structure of the worker (stage 2, point 2): `route`, `kunde`, `arbeitsordner` and `projekt` of the orchestrator,
/// `harness`, `modell` and `effort` of the line, fassung 2 without a name. Nothing else of the orchestrator goes over. The worker
/// inherits the project of the orchestrator (decision of the orchestrator, 09.12.2026, addendum A85); an orchestrator without a
/// project (`projekt` missing or `null`) gives a worker without the key, as before. A `projekt` of another type, which the check
/// of the orchestrator's start never lets through, gives no start (fail closed).
pub(crate) fn worker_start(orchestrator: &Value, fuer: &Fuer, a: &Anforderung) -> Option<Value> {
    let ordner = orchestrator.get("arbeitsordner")?.as_str()?;
    let projekt = match orchestrator.get("projekt") {
        None | Some(Value::Null) => None,
        Some(Value::String(p)) => Some(p.clone()),
        Some(_) => return None,
    };
    let mut start = json!({"fassung": 2, "harness": a.harness, "modell": a.modell, "route": fuer.route, "kunde": fuer.kunde,
                           "arbeitsordner": ordner, "effort": a.effort, "name": null});
    if let Some(p) = projekt {
        start["projekt"] = Value::String(p);
    }
    Some(start)
}

impl Dienst {
    /// The answer of the first start of the identifier `k`: kept, and sent the same to every viewer that sent `k` meanwhile.
    pub(crate) fn start_ausgang(&mut self, k: &str, a: &Ausgang) {
        for nr in self.starts.beantwortet(k, a.clone()) {
            self.ausgang_senden(nr, a);
        }
    }

    /// The answer `a` once more, to viewer `nr` (a repeat of an identifier, `startkennung.rs`): the same session or the same refusal.
    pub(crate) fn ausgang_senden(&mut self, nr: u64, a: &Ausgang) {
        match a {
            Ausgang::Gestartet(sitzung) => {
                let gestartet = json!({"t": self.jetzt(), "art": "Gestartet", "sitzung": sitzung});
                self.nachricht_an(nr, &gestartet, None);
            }
            Ausgang::Abgelehnt(ab) => self.start_ablehnen(nr, ab),
        }
    }

    /// A start whose viewer is gone: the next viewer that sent the same identifier and is still there takes it over. `None` when there
    /// is none (the identifier is free again) or the start carries no identifier.
    pub(crate) fn start_uebergeben(&mut self, ziel: &Ziel) -> Option<Ziel> {
        let Ziel::Betrachter(_, Some(k)) = ziel else {
            return None;
        };
        while let Some(nr) = self.starts.naechster(k) {
            if crate::dienst::sendbar(self.betrachter.get(&nr)) {
                return Some(Ziel::Betrachter(nr, Some(k.clone())));
            }
        }
        self.starts.freigeben(k);
        None
    }

    /// The refusal of a start to whom it belongs.
    pub(crate) fn ziel_ablehnen(&mut self, ziel: &Ziel, a: &Abgelehnt) {
        match ziel {
            Ziel::Betrachter(nr, kennung) => {
                self.start_ablehnen(*nr, a);
                if let Some(k) = kennung {
                    self.start_ausgang(k, &Ausgang::Abgelehnt(a.clone()));
                }
            }
            Ziel::Meldung(orchestrator) => {
                self.meldung_antworten(orchestrator, &abgelehnt_zeile(&a.code));
            }
        }
    }

    /// The answer to the open request of the run of `sitzung`; dropped when the session has no report path any more (its end).
    pub(crate) fn meldung_antworten(&mut self, sitzung: &str, zeile: &[u8]) {
        if let Some(m) = self
            .finde(sitzung)
            .and_then(|k| self.sitzungen[k].meldung.as_mut())
        {
            m.antworten(zeile);
        }
    }

    /// The deadline of the answer to a worker start: [`START_FRIST`], or `lauf.start_frist_ms` when it is set (only the test build
    /// reads that key, `startdatei.rs`; the delivered build refuses it, so there it is always [`START_FRIST`]).
    pub(crate) fn start_frist(&self) -> Duration {
        self.cfg
            .lauf
            .as_ref()
            .and_then(|l| l.start_frist_ms)
            .map_or(START_FRIST, Duration::from_millis)
    }

    /// `frei <sitzung>` to the orchestrator of each worker whose `lauf` sent `laeuft` as its first line (Nachtrag "Modellwahl beim
    /// Start", point 2). Once per worker.
    pub(crate) fn startantworten_laeuft(&mut self) {
        let frei: Vec<(String, String)> = self
            .sitzungen
            .iter_mut()
            .filter(|s| {
                s.meldung
                    .as_ref()
                    .is_some_and(crate::meldung::Meldeweg::laeuft)
            })
            .filter_map(|s| {
                let sid = s.sid.clone()?;
                Some((s.antwort_an.take()?.0, sid))
            })
            .collect();
        for (orchestrator, sid) in frei {
            self.meldung_antworten(&orchestrator, format!("frei {sid}\n").as_bytes());
        }
    }

    /// A worker without `laeuft` and without a code line at the end of its deadline (Nachtrag "Modellwahl beim Start", point 2): the
    /// orchestrator gets `abgelehnt start_frist`, and the service ends the session of the worker as `Beenden` does (SIGHUP, up to 1 s,
    /// SIGKILL). The answer is given, so a later line changes nothing.
    pub(crate) fn startfristen_pruefen(&mut self) {
        let jetzt = Instant::now();
        let mut abgelaufen = Vec::new();
        for s in &mut self.sitzungen {
            // due at `bis` itself; the rest of the deadline, not a comparison, decides (no border of `<` and `<=` to tell apart)
            let offen =
                |(_, bis): &(String, Instant)| !bis.saturating_duration_since(jetzt).is_zero();
            if s.ist_beendet() || s.antwort_an.as_ref().is_none_or(offen) {
                continue;
            }
            if let Some((orchestrator, _)) = s.antwort_an.take() {
                abgelaufen.push(orchestrator);
            }
            s.angaben.beendet_von_uns = true;
            s.beenden_anstossen();
        }
        for orchestrator in abgelaufen {
            self.meldung_antworten(&orchestrator, &abgelehnt_zeile(START_FRIST_GRUND));
        }
    }

    /// The running workers of the orchestrator `sitzung`, with the starts of its workers that wait for the authority.
    fn laufende_worker(&self, sitzung: &str) -> u64 {
        let laufend = self
            .sitzungen
            .iter()
            .filter(|s| s.angaben.orchestrator.as_deref() == Some(sitzung) && !s.ist_beendet())
            .count();
        let wartend = self
            .wartend
            .values()
            .filter(|w| w.worker.as_ref().is_some_and(|(o, _)| o == sitzung))
            .count();
        u64::try_from(laufend + wartend).unwrap_or(u64::MAX)
    }

    /// What `worker.anfordern` names for the orchestrator `sitzung`: the session itself, its running workers, `route` and `kunde`.
    pub(crate) fn fuer(&self, sitzung: &str) -> Option<Fuer> {
        let k = self.finde(sitzung)?;
        let (route, kunde) = route_und_kunde(self.sitzungen[k].angaben.start.as_ref()?)?;
        Some(Fuer {
            sitzung: sitzung.to_owned(),
            laufend: self.laufende_worker(sitzung),
            route,
            kunde,
        })
    }

    /// The valid requests that came on the report paths in this turn: each goes to the thread of the authority (the loop never
    /// waits). Without the thread the answer is `stelle_nicht_erreichbar`, as in stage 1.
    pub(crate) fn anforderungen_abholen(&mut self) {
        let neu: Vec<(String, Anforderung)> = self
            .sitzungen
            .iter_mut()
            .filter_map(|s| {
                let sid = s.sid.clone()?;
                Some((sid, s.meldung.as_mut()?.anforderung_nehmen()?))
            })
            .collect();
        for (sitzung, anforderung) in neu {
            let Some(fuer) = self.fuer(&sitzung) else {
                self.meldung_antworten(&sitzung, &abgelehnt_zeile("start_form"));
                continue;
            };
            // `stufe:<name>` stands for a model of that stage (A29, A87; contract `modellwahl`, section 12). It is resolved before the
            // authority, so the authority checks the concrete route and class (A170); `stufenwahl.rs` goes on from here.
            if let Some(name) = modellwahl::stufe::stufenname(&anforderung.modell) {
                let name = name.to_owned();
                self.stufe_weiter(&name, fuer, anforderung, None);
            } else {
                self.anforderung_senden(fuer, anforderung);
            }
        }
    }

    /// The request to the thread of the authority; without the thread the answer is `stelle_nicht_erreichbar` (as in stage 1).
    pub(crate) fn anforderung_senden(&mut self, fuer: Fuer, anforderung: Anforderung) {
        let sitzung = fuer.sitzung.clone();
        let gesendet = self
            .stelle
            .as_ref()
            .is_some_and(|faden| faden.auftrag(Auftrag::Anfordern { fuer, anforderung }));
        if !gesendet {
            self.meldung_antworten(&sitzung, crate::meldung::ANTWORT_STELLE);
        }
    }

    /// The answer of the authority to `worker.anfordern`. The orchestrator has ended or lost its report path: nothing starts (stage
    /// 2, point 4). A failure goes to the run as `abgelehnt <code>`; `frei` starts the worker through the whole way of `Starten`.
    pub(crate) fn stelle_angefordert(
        &mut self,
        fuer: &Fuer,
        anforderung: &Anforderung,
        ergebnis: Result<String, Fehlschlag>,
    ) {
        // an orchestrator that has ended has no report path any more, so no answer reaches it; `Starten` refuses its worker with
        // `orchestrator_beendet` (DI-L1 point 2) before anything is made
        let Some(k) = self.finde(&fuer.sitzung) else {
            return;
        };
        let o = &self.sitzungen[k];
        let zusage = match ergebnis {
            Ok(z) => z,
            Err(f) => {
                let zeile = crate::stelle::meldeantwort(&Err(f), "");
                return self.meldung_antworten(&fuer.sitzung, &zeile);
            }
        };
        let Some(start) = o
            .angaben
            .start
            .as_ref()
            .and_then(|s| worker_start(s, fuer, anforderung))
        else {
            return self.meldung_antworten(&fuer.sitzung, &abgelehnt_zeile("start_form"));
        };
        let worker = Some((fuer.sitzung.clone(), anforderung.rolle.clone()));
        self.starten_fuer(
            Ziel::Meldung(fuer.sitzung.clone()),
            &start,
            Ok(worker),
            None,
            Some(&zusage),
        );
    }

    /// The first step of a start with `lauf.stelle`: `sitzung.starten` with the bytes of the start file, with a worker also
    /// `orchestrator` and `zusage`. The identifier stays taken whatever comes; the start waits and counts as a running session.
    pub(crate) fn stelle_fragen(&mut self, w: Wartestart, zusage: Option<&str>) {
        self.naechste = self.naechste.max(w.n);
        let orchestrator = w.worker.as_ref().map(|(o, _)| o.as_str());
        let eingabe = startdatei_inhalt_git(
            &w.anfrage,
            &w.kennung,
            self.marker.as_ref(),
            w.alt.as_deref(),
            w.git.as_ref(),
        )
        .and_then(|b| crate::stelle::starten_eingabe(&b, orchestrator, zusage))
        .map(|mut e| {
            // stage 16b: the measured account of the viewer that started; a worker and a viewer of `dienst.sock` send none
            if let Ziel::Betrachter(nr, _) = &w.ziel
                && let Some(wer) = self.betrachter.get(nr).and_then(|b| b.wer.as_ref())
            {
                crate::stelle::konto_einsetzen(&mut e, wer);
            }
            e
        });
        let gesendet = eingabe.is_some_and(|eingabe| {
            self.stelle.as_ref().is_some_and(|faden| {
                faden.auftrag(Auftrag::Starten {
                    sitzung: w.kennung.clone(),
                    eingabe,
                })
            })
        });
        if !gesendet {
            crate::loeschen::sitzung_entfernen(self.wurzel.as_fd(), &w.kennung);
            return self.ziel_ablehnen(&w.ziel, &Abgelehnt::fest(crate::stelle::NICHT_ERREICHBAR));
        }
        self.wartend.insert(w.kennung.clone(), w);
    }

    /// The answer of the authority to `sitzung.starten`. A refusal or a failure removes the folder of the session (DI12 point 12,
    /// through the descriptors) and refuses the start; the identifier stays taken. Then the checks that may have changed while the
    /// start waited (the orchestrator, a continued session, the raster number), then `lauf`.
    pub(crate) fn stelle_gestartet(&mut self, kennung: &str, ergebnis: Result<(), Fehlschlag>) {
        let Some(w) = self.wartend.remove(kennung) else {
            return;
        };
        let rahmen_max = self.cfg.lauf.as_ref().map_or(0, |l| l.rahmen_max);
        let fehler = match ergebnis {
            Err(f) => Some(abgelehnt_von(f)),
            Ok(()) => self.noch_startbar(&w).err(),
        };
        let nummer = match fehler {
            Some(a) => Err(a),
            None => self
                .rahmen_waehlen(w.n, rahmen_max)
                .ok_or_else(|| Abgelehnt::fest("nummern_erschoepft")),
        };
        match nummer {
            Ok(nummer) => self.start_abschliessen(w, nummer),
            Err(a) => {
                crate::loeschen::sitzung_entfernen(self.wurzel.as_fd(), &w.kennung);
                self.ziel_ablehnen(&w.ziel, &a);
            }
        }
    }

    /// The orchestrator of a worker still runs (DI-L1 point 2, stage 2 point 4), the session a start continues is not continued
    /// by another start that came first (DI-L3 point 2), and the route state still admits the start ([`Self::routenlage_erneut`]).
    fn noch_startbar(&self, w: &Wartestart) -> Result<(), Abgelehnt> {
        self.noch_startbar_fuer(w.worker.as_ref(), &w.anfrage, w.alt.as_deref())
    }

    /// [`Self::noch_startbar`] for the parts of a start (also a start after its measurement, `messung.rs`).
    pub(crate) fn noch_startbar_fuer(
        &self,
        worker: Option<&(String, String)>,
        anfrage: &Startanfrage,
        alt: Option<&str>,
    ) -> Result<(), Abgelehnt> {
        if let Some((orchestrator, _)) = worker {
            self.orchestrator_pruefen(orchestrator, &meta_von(anfrage)[3])?;
        }
        let fortgesetzt = alt
            .and_then(|a| self.finde(a))
            .is_some_and(|v| self.sitzungen[v].angaben.fortgesetzt_als.is_some());
        if fortgesetzt {
            return Err(Abgelehnt::fest("schon_fortgesetzt"));
        }
        self.routenlage_erneut(anfrage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use start::Startform as _;

    /// The working folder of the starts in these tests, by the path rule of the system that runs them (stage 11 of contract 1):
    /// an absolute POSIX path, or a Windows path under Windows. `start_form` reads with that rule, so a fixed POSIX path would
    /// break stage 11 under Windows (`start.ordner_ungueltig`) before the stage the test is about.
    fn ordner() -> &'static str {
        match start::Pfadform::dieses_system() {
            start::Pfadform::Posix => "/tmp/p",
            start::Pfadform::Windows => "C:\\p",
        }
    }

    fn a() -> Anforderung {
        Anforderung {
            rolle: "pruefer".to_owned(),
            harness: "pi".to_owned(),
            modell: "qwen3:8b".to_owned(),
            effort: "low".to_owned(),
        }
    }

    /// Nachtrag "Modellwahl beim Start", point 2: the answer at the end of a worker before its answer: `frei` after `laeuft` (also
    /// with a reason), the reason of the code line, else `start_frist`; once only, and none for a session without an orchestrator.
    #[test]
    fn die_antwort_am_ende_des_workers() {
        let neu = |grund: Option<&str>| {
            let kern = zustandskern::Sitzungskern::neu(
                &json!({"personen": {"anna": {}}, "sitzungen": []}),
            )
            .expect("core");
            let mut s = Sitzung::raum(kern);
            s.sid = Some("s-2".to_owned());
            s.grund = grund.map(str::to_owned);
            s.antwort_an = Some(("s-1".to_owned(), Instant::now()));
            s
        };
        let zeile = |s: &mut Sitzung, laeuft: bool| antwort_am_ende(s, laeuft);
        let mut s = neu(None);
        assert_eq!(
            zeile(&mut s, true),
            Some(("s-1".to_owned(), b"frei s-2\n".to_vec()))
        );
        assert_eq!(zeile(&mut s, true), None, "once only");
        let mut s = neu(Some("lauf.harness_fehlt"));
        assert_eq!(
            zeile(&mut s, true).map(|x| x.1),
            Some(b"frei s-2\n".to_vec())
        );
        let mut s = neu(Some("lauf.modell_nicht_waehlbar"));
        assert_eq!(
            zeile(&mut s, false).map(|x| x.1),
            Some(b"abgelehnt lauf.modell_nicht_waehlbar\n".to_vec())
        );
        let mut s = neu(None);
        assert_eq!(
            zeile(&mut s, false).map(|x| x.1),
            Some(b"abgelehnt start_frist\n".to_vec())
        );
        let mut s = neu(None);
        s.antwort_an = None;
        assert_eq!(zeile(&mut s, true), None);
    }

    /// Nachtrag "Modellwahl beim Start", point 2: the deadline is the fixed number of contract 1, the reason a fixed word.
    #[test]
    fn die_frist_ist_fest_330_s() {
        assert_eq!(START_FRIST, Duration::from_secs(330));
        assert_eq!(
            abgelehnt_zeile(START_FRIST_GRUND),
            b"abgelehnt start_frist\n"
        );
    }

    #[test]
    fn der_worker_ohne_projekt_erbt_route_kunde_und_ordner() {
        let orchestrator = json!({"fassung": 2, "harness": "claude", "modell": "m", "route": "cloud-beispiel", "kunde": "k-beispiel",
                                  "arbeitsordner": "/tmp/p", "effort": "high", "name": "Haupt"});
        let (route, kunde) = route_und_kunde(&orchestrator).expect("route");
        let fuer = Fuer {
            sitzung: "s-1".to_owned(),
            laufend: 0,
            route,
            kunde,
        };
        assert_eq!(
            worker_start(&orchestrator, &fuer, &a()),
            Some(
                json!({"fassung": 2, "harness": "pi", "modell": "qwen3:8b", "route": "cloud-beispiel", "kunde": "k-beispiel",
                        "arbeitsordner": "/tmp/p", "effort": "low", "name": null})
            )
        );
        let ohne_kunde = json!({"route": "r", "kunde": null, "arbeitsordner": "/x"});
        assert_eq!(route_und_kunde(&ohne_kunde), Some(("r".to_owned(), None)));
        for falsch in [
            json!({"kunde": null, "arbeitsordner": "/x"}),
            json!({"route": "r", "arbeitsordner": "/x"}),
            json!({"route": "r", "kunde": 1}),
            json!({"route": 1, "kunde": null}),
        ] {
            assert_eq!(route_und_kunde(&falsch), None, "{falsch}");
        }
        assert_eq!(worker_start(&json!({"route": "r"}), &fuer, &a()), None);
    }

    /// The worker inherits the project of its orchestrator (decision of the orchestrator, 09.12.2026); without one it gets no key,
    /// as before. The inherited project passes the check of `Starten` and stands in the start of the worker.
    #[test]
    fn der_worker_erbt_das_projekt_des_orchestrators() {
        let fuer = Fuer {
            sitzung: "s-1".to_owned(),
            laufend: 0,
            route: "lokal-beispiel".to_owned(),
            kunde: None,
        };
        let orchestrator = |projekt: Option<Value>| {
            let mut o = json!({"fassung": 2, "harness": "claude", "modell": "m", "route": "lokal-beispiel", "kunde": null,
                               "arbeitsordner": ordner(), "effort": "high", "name": "Haupt"});
            if let Some(p) = projekt {
                o["projekt"] = p;
            }
            o
        };
        let ohne = json!({"fassung": 2, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-beispiel", "kunde": null,
                          "arbeitsordner": ordner(), "effort": "low", "name": null});
        let mut mit = ohne.clone();
        mit["projekt"] = json!("p-1");
        assert_eq!(
            worker_start(&orchestrator(Some(json!("p-1"))), &fuer, &a()),
            Some(mit.clone())
        );
        for o in [orchestrator(None), orchestrator(Some(Value::Null))] {
            let start = worker_start(&o, &fuer, &a()).expect("start");
            assert_eq!(start, ohne, "{o}");
            assert_eq!(
                crate::starten::start_form(&start).expect("valid").projekt(),
                None
            );
        }
        for falsch in [json!(1), json!(true), json!(["p-1"]), json!({"p": 1})] {
            assert_eq!(
                worker_start(&orchestrator(Some(falsch.clone())), &fuer, &a()),
                None,
                "{falsch}"
            );
        }
        let anfrage = crate::starten::start_form(&mit).expect("valid");
        assert_eq!(anfrage.projekt(), Some("p-1"));
    }

    /// The worker inherits the customer of its orchestrator and goes through stage 16a of contract 1 like any start: on a
    /// cloud route the customer blocks it; on a local route the customer allows, it gets the answer it gets without a customer.
    #[test]
    fn the_worker_inherits_the_customer_into_stage_16a() {
        let einst = einstellungen::lesen(include_bytes!(
            "../tests/werkzeug/einstellungen/vorfuehrung.json"
        ))
        .expect("settings");
        let pruef = |orchestrator: &Value| {
            let (route, kunde) = route_und_kunde(orchestrator).expect("route");
            let fuer = Fuer {
                sitzung: "s-1".to_owned(),
                laufend: 0,
                route,
                kunde,
            };
            let start = worker_start(orchestrator, &fuer, &a()).expect("start");
            let anfrage = crate::starten::start_form(&start).map_err(|f| f.code)?;
            crate::starten::start_pruefen(&anfrage, &einst).map_err(|f| f.code)
        };
        let orchestrator = |route: &str, kunde: Value| {
            json!({"fassung": 2, "harness": "claude", "modell": "m", "route": route, "kunde": kunde,
                   "arbeitsordner": ordner(), "effort": "high", "name": "Haupt"})
        };
        assert_eq!(
            pruef(&orchestrator("cloud-beispiel", json!("k-beispiel"))),
            Err("start.kunde_route_gesperrt".to_owned())
        );
        let lokal = pruef(&orchestrator("lokal-beispiel", json!("k-beispiel")));
        assert_ne!(lokal, Err("start.kunde_route_gesperrt".to_owned()));
        assert_eq!(lokal, pruef(&orchestrator("lokal-beispiel", Value::Null)));
    }

    #[test]
    fn die_antwortzeile_traegt_den_code_in_der_form_der_meldung() {
        assert_eq!(
            abgelehnt_zeile("start.modell_route"),
            b"abgelehnt start.modell_route\n"
        );
        assert_eq!(
            abgelehnt_zeile("stelle.zusage_ungueltig"),
            b"abgelehnt stelle.zusage_ungueltig\n"
        );
        let lang = format!("stelle.{}", "a".repeat(58));
        assert_eq!(lang.len(), 65);
        assert_eq!(
            abgelehnt_zeile(&lang),
            b"abgelehnt stelle_antwort_ungueltig\n"
        );
        assert_eq!(
            abgelehnt_zeile(&lang[..64]),
            format!("abgelehnt {}\n", &lang[..64]).into_bytes()
        );
        for falsch in ["", "Stelle.x", "a b", "a-b"] {
            assert_eq!(
                abgelehnt_zeile(falsch),
                b"abgelehnt stelle_antwort_ungueltig\n",
                "{falsch}"
            );
        }
    }

    #[test]
    fn eine_ablehnung_der_stelle_traegt_ihren_code() {
        let a = abgelehnt_von(Fehlschlag::Stelle("stelle.zusage_ungueltig".to_owned()));
        assert_eq!(
            (a.grund.as_str(), a.code.as_str(), a.text.as_str()),
            (
                "stelle_abgelehnt",
                "stelle.zusage_ungueltig",
                "Stelle lehnt ab"
            )
        );
        let b = abgelehnt_von(Fehlschlag::Dienst(crate::stelle::NICHT_ERREICHBAR));
        assert_eq!(
            (b.grund.as_str(), b.code.as_str(), b.text.as_str()),
            (
                crate::stelle::NICHT_ERREICHBAR,
                crate::stelle::NICHT_ERREICHBAR,
                "Stelle nicht erreichbar"
            )
        );
        let c = abgelehnt_von(Fehlschlag::Dienst(crate::stelle::ANTWORT_UNGUELTIG));
        assert_eq!(c.text, "Antwort der Stelle ungueltig");
    }
}

//! The sessions as the page manages them (contract, "Nachtrag 26.11.2026: Oberfläche L1, L2, L3, L5, L6, L11"): workers with their
//! orchestrator (DI-L1), `Umbenennen`, `Fortsetzen`, `Wiederbeleben` and `Loeschen` (DI-L3), the new fields of the `Sitzungsliste`
//! and the kind of the end (DI-L5). The events are the service's own, like `Starten` and `Beenden`: the core never sees them.

use serde_json::{Map, Value, json};

use crate::dienst::{Dienst, sendbar};
use crate::sitzung::Sitzung;
use crate::starten::Abgelehnt;

/// The most characters of a name (DI-L3 point 1).
pub(crate) const NAME_MAX: usize = 64;
/// The most characters of an identifier of `orchestrator` and `rolle` (DI-L1 point 1, form of contract 2).
const KENNUNG_MAX: usize = 64;
/// The role of a worker when `Starten` names none (DI-L1 point 1).
pub(crate) const ROLLE_VORGABE: &str = "worker";

/// How a session ended (DI-L5 point 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EndeArt {
    /// By the event `Beenden`.
    Beenden,
    /// By itself.
    Selbst,
    /// By the end of the service (SIGTERM, SIGINT); only in the Bestand.
    Dienstende,
    /// It still ran when the last run of the service ended without an orderly end (read from the Bestand).
    Neustart,
}

/// What the page knows of a session beyond the core: name, start structure, orchestrator, continuation and the kind of the end.
#[derive(Debug, Default)]
pub(crate) struct Angaben {
    /// The name of `Umbenennen` (DI-L3 point 1), `""` before.
    pub(crate) name: String,
    /// `arbeitsordner` of the start structure, `""` for the session of `kind` (DI-L5 point 1).
    pub(crate) ordner: String,
    /// The start structure of the request, as it came (DI-L3 point 2, DI-L5 point 3); `None` for the session of `kind`.
    pub(crate) start: Option<Value>,
    /// The session of the orchestrator of a worker (DI-L1).
    pub(crate) orchestrator: Option<String>,
    /// The role of a worker (DI-L1).
    pub(crate) rolle: Option<String>,
    /// The session this one continues (DI-L3 point 2).
    pub(crate) fortsetzung_von: Option<String>,
    /// The session that continues this one (DI-L3 point 2).
    pub(crate) fortgesetzt_als: Option<String>,
    /// How it ended; `None` while it runs.
    pub(crate) ende: Option<EndeArt>,
    /// `Beenden` asked the child to end.
    pub(crate) beendet_von_uns: bool,
    /// The end has no code (an entry of the Bestand that still ran, DI-L5 point 4).
    pub(crate) ohne_code: bool,
    /// The fallback the service took for this start by the human (Nachtrag "Modellwahl beim Start", point 3); `None` without one.
    pub(crate) modellwahl: Option<crate::rueckfall::Hinweis>,
    /// `pausiert` or `aus` (Nachtrag 08.12.2026, DI-R1); `None` for a session that runs or ended.
    pub(crate) ruhe: Option<crate::ruhe::Ruhe>,
    /// The number of waiting messages (DI-R7), 0 to 999.
    pub(crate) eingang: u32,
    /// The failed waking of a resting session (DI-R5 points 6 and 7).
    pub(crate) weckfehler: Option<crate::ruhe::Weckfehler>,
    /// The viewer of a waking that waits for the end of the child (DI-R5 point 2).
    pub(crate) wecken: Option<u64>,
    /// Why the waking was asked for (DI-R5 point 1); kept until the fold, where the line `sitzung.gefaltet` names it. `None` for a
    /// waking the service no longer knows the reason of (from before a restart).
    pub(crate) weckgrund: Option<crate::ruhe::Weckgrund>,
    /// `lauf` sent the line `laeuft` (kept at the end of the child, when the report path goes).
    pub(crate) lief: bool,
    /// The identifier of the stand of a loss that the last refused `Loeschen` offered (decision of the orchestrator, 15.12.2026); only a
    /// `Loeschen` that names it in `verlust` accepts the loss. Kept in memory only: after a restart of the service the offer is gone.
    pub(crate) verlust: Option<String>,
    /// The zone of the route at the start, `{name, praefix}` (Nachtrag "Routenlage (A46, A129)"); `None` without one. Kept in
    /// memory only: an entry of the Bestand after a restart has none.
    pub(crate) zone: Option<Value>,
}

/// `true` for a text in the form of an identifier of contract 2: `^[a-z0-9][a-z0-9._-]{0,63}$`.
pub(crate) fn ist_kennung(t: &str) -> bool {
    let b = t.as_bytes();
    let erstes = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    let weitere = |c: u8| erstes(c) || matches!(c, b'.' | b'_' | b'-');
    !b.is_empty() && b.len() <= KENNUNG_MAX && erstes(b[0]) && b[1..].iter().all(|&c| weitere(c))
}

/// DI-L3 point 1: 1 to 64 Unicode scalar values, no character below 0x20 or from 0x7f to 0x9f, no white space at the start or the end.
pub(crate) fn name_gueltig(name: &str) -> bool {
    let steuer = |c: char| c < '\u{20}' || ('\u{7f}'..='\u{9f}').contains(&c);
    let zahl = name.chars().count();
    (1..=NAME_MAX).contains(&zahl) && !name.chars().any(steuer) && name.trim() == name
}

/// DI-L5 point 1: the display name is the last part of the working folder; `""` for `""` and `/`. Under Linux and macOS only `/`
/// separates and `\` is a character of the name; under Windows `\` and `/` separate (`crate::sys::projekt_von`).
pub(crate) fn projekt_von(ordner: &str) -> &str {
    #[cfg(windows)]
    if let Some(projekt) = crate::sys::projekt_von(ordner) {
        return projekt;
    }
    let ohne = ordner.trim_end_matches('/');
    ohne.rsplit('/').next().unwrap_or("")
}

/// The keys `orchestrator` and `rolle` of `Starten` (DI-L1 points 1 and 2): `None` without them; the role defaults to `worker`.
///
/// # Errors
/// `start_form`: `orchestrator` is no identifier, or `rolle` stands without `orchestrator` or is no identifier.
pub(crate) fn worker_form(
    ereignis: &Map<String, Value>,
) -> Result<Option<(String, String)>, Abgelehnt> {
    if !ereignis.contains_key("orchestrator") && !ereignis.contains_key("rolle") {
        return Ok(None);
    }
    let kennung = |k: &str| {
        ereignis
            .get(k)
            .and_then(Value::as_str)
            .filter(|t| ist_kennung(t))
    };
    let Some(orchestrator) = kennung("orchestrator") else {
        return Err(Abgelehnt::fest("start_form"));
    };
    let rolle = match ereignis.get("rolle") {
        None => ROLLE_VORGABE,
        Some(_) => kennung("rolle").ok_or_else(|| Abgelehnt::fest("start_form"))?,
    };
    Ok(Some((orchestrator.to_owned(), rolle.to_owned())))
}

impl Sitzung {
    /// `beendet` for the list: the child has ended, or the service ended it at its own end (DI-L5 point 2). A resting session is never
    /// `beendet`, although its child ended (Nachtrag 08.12.2026, DI-R1 point 1).
    pub(crate) fn ist_beendet(&self) -> bool {
        !self.ruht() && (self.kind_ende.is_some() || self.angaben.ende.is_some())
    }

    /// The code of the end for the list, the workers and the Bestand; none for an entry of the Bestand that still ran.
    pub(crate) fn ende_code(&self) -> Option<u32> {
        self.kind_ende.filter(|_| !self.angaben.ohne_code)
    }

    /// DI-L5 point 2: it ended by itself with a code other than 0, or it still ran at the end of the last run of the service.
    pub(crate) fn abgestuerzt(&self) -> bool {
        match self.angaben.ende {
            Some(EndeArt::Neustart) => true,
            Some(EndeArt::Selbst) => self.ende_code().is_some_and(|c| c != 0),
            _ => false,
        }
    }

    /// The fields of DI-L5 point 1 in an entry of the list.
    pub(crate) fn listenfelder(&self, x: &mut Value) {
        let a = &self.angaben;
        x["name"] = json!(a.name);
        x["ordner"] = json!(a.ordner);
        x["projekt"] = json!(projekt_von(&a.ordner));
        if self.ist_beendet() {
            x["abgestuerzt"] = json!(self.abgestuerzt());
        }
        if let Some(v) = &a.fortsetzung_von {
            x["fortsetzung_von"] = json!(v);
        }
        if let Some(v) = &a.fortgesetzt_als {
            x["fortgesetzt_als"] = json!(v);
        }
        // Nachtrag "Modellwahl beim Start", point 3: only an entry whose start took the fallback has the field
        if let Some(h) = a.modellwahl {
            x["modellwahl"] = h.feld();
        }
        // Nachtrag "Routenlage (A46, A129)": only an entry whose route had a zone at the start has the field
        if let Some(z) = &a.zone {
            x["zone"] = z.clone();
        }
        // Nachtrag 08.12.2026, DI-R8 point 1
        self.ruhe_felder(x);
    }
}

impl Dienst {
    /// DI-L1 point 3: the workers in the order of the start.
    pub(crate) fn agenten_liste(&self) -> Vec<Value> {
        self.sitzungen
            .iter()
            .filter(|s| !s.sid.as_ref().is_some_and(|sid| self.entfernt.contains(sid)))
            .filter(|s| !self.verborgen(s))
            .filter_map(|s| {
                let sid = s.sid.as_ref()?;
                let orchestrator = s.angaben.orchestrator.as_ref()?;
                let mut x = json!({"worker": sid, "sitzung": orchestrator, "rolle": s.angaben.rolle, "modell": s.meta[1],
                                   "zustand": if s.ist_beendet() { "beendet" } else { "laeuft" }, "nr": s.nr});
                if let Some(code) = s.ende_code() {
                    x["code"] = json!(code);
                }
                s.ruhe_felder(&mut x);
                Some(x)
            })
            .collect()
    }

    /// The message `Agenten` of the service (DI-L1 point 3).
    pub(crate) fn agenten_nachricht(&mut self) -> Value {
        let agenten = self.agenten_liste();
        json!({"t": self.jetzt(), "art": "Agenten", "agenten": agenten})
    }

    /// After a change of the list: the list to everyone, then `Agenten` when the list of the workers changed (DI-L1 point 4), then the
    /// Bestand (DI-L5 point 3).
    pub(crate) fn liste_und_agenten(&mut self) {
        self.liste_senden();
        let neu = self.agenten_liste();
        if neu != self.agenten_letzt {
            self.agenten_letzt = neu;
            let nummern: Vec<u64> = self.betrachter.keys().copied().collect();
            for nr in nummern {
                if sendbar(self.betrachter.get(&nr)) {
                    let nachricht = self.agenten_nachricht();
                    self.nachricht_an(nr, &nachricht, None);
                }
            }
        }
        self.bestand_schreiben();
    }

    /// `Umbenennen` (DI-L3 point 1): running and ended sessions, the session of `kind` too.
    pub(crate) fn umbenennen(&mut self, nr: u64, ereignis: &Map<String, Value>) {
        let form = ereignis.len() == 3 && ereignis.contains_key("name");
        let Some(sid) = ereignis
            .get("sitzung")
            .and_then(Value::as_str)
            .filter(|_| form)
        else {
            return self.ablehnen(nr, &json!({"grund": "umbenennen_form"}));
        };
        let Some(k) = self.finde(sid) else {
            return self.ablehnen(nr, &json!({"grund": "sitzung_unbekannt"}));
        };
        let Some(name) = ereignis
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| name_gueltig(n))
        else {
            return self.ablehnen(nr, &json!({"grund": "name_ungueltig"}));
        };
        name.clone_into(&mut self.sitzungen[k].angaben.name);
        self.liste_und_agenten();
    }

    /// `Fortsetzen` and `Wiederbeleben` (DI-L3 points 2 and 3): the way of `Starten` with the stored start structure and with the
    /// orchestrator and the role of the old session; a new identifier, a new folder, a new child.
    pub(crate) fn fortsetzen(&mut self, nr: u64, ereignis: &Map<String, Value>, wieder: bool) {
        let form = if wieder {
            "wiederbeleben_form"
        } else {
            "fortsetzen_form"
        };
        let Some(sid) = ereignis
            .get("sitzung")
            .and_then(Value::as_str)
            .filter(|_| ereignis.len() == 2)
        else {
            return self.start_ablehnen(nr, &Abgelehnt::fest(form));
        };
        let Some(k) = self.finde(sid) else {
            return self.start_ablehnen(nr, &Abgelehnt::fest("sitzung_unbekannt"));
        };
        let s = &self.sitzungen[k];
        // Nachtrag 08.12.2026, DI-R5 point 1 and DI-R6 point 4: `Fortsetzen` wakes a resting session; it never crashed
        if s.ruht() {
            if wieder {
                return self.start_ablehnen(nr, &Abgelehnt::fest("nicht_abgestuerzt"));
            }
            return self.ruhe_fortsetzen(nr, k);
        }
        let grund = if !s.ist_beendet() {
            Some("sitzung_laeuft")
        } else if wieder && !s.abgestuerzt() {
            Some("nicht_abgestuerzt")
        } else if s.angaben.fortgesetzt_als.is_some() {
            Some("schon_fortgesetzt")
        } else {
            None
        };
        if let Some(g) = grund {
            return self.start_ablehnen(nr, &Abgelehnt::fest(g));
        }
        // DI-L3 point 2 (Nachtrag 27.11.2026): only a stored start structure of version 2 can be continued. The session from `kind` has
        // none, and a session of version 1 has no conversation to continue (contract `start`, Vorgänger der Fassung 1); both are
        // `nicht_fortsetzbar`, before any folder, file or number.
        let Some(start) = s
            .angaben
            .start
            .clone()
            .filter(|st| st.get("fassung") != Some(&json!(1)))
        else {
            return self.start_ablehnen(nr, &Abgelehnt::fest("nicht_fortsetzbar"));
        };
        let worker = s
            .angaben
            .orchestrator
            .clone()
            .map(|o| (o, s.angaben.rolle.clone().unwrap_or_default()));
        let alt = sid.to_owned();
        self.starten_mit(nr, &start, Ok(worker), Some(&alt));
    }

    /// `Loeschen` (DI-L3 points 4 and 5): only an ended session of `Starten`, with its identifier as the confirmation, never one that
    /// leads a running worker. It takes the entry out of the list and the Bestand with the ended workers of the session, the core and
    /// the carrier, and every subscription; the raster number is free. No file goes: the folder of the session went at its end (DI12
    /// point 12), and nothing outside the folder of the service is touched. The identifier is never handed out again. The optional
    /// field `verlust` accepts the loss that a refused `Loeschen` offered before (decision of the orchestrator, 15.12.2026).
    pub(crate) fn loeschen(&mut self, nr: u64, ereignis: &Map<String, Value>) {
        self.loeschen_mit(nr, ereignis, false);
    }

    /// [`Self::loeschen`]. `stumm`: the call comes from the end of a call `holen --buendel` that waited for this `Loeschen`; it gives no
    /// interim answer again.
    fn loeschen_mit(&mut self, nr: u64, ereignis: &Map<String, Value>, stumm: bool) {
        // `verlust` (decision of the orchestrator, 15.12.2026): the second, own confirmation of a loss, a text
        let form = ereignis
            .keys()
            .all(|k| matches!(k.as_str(), "art" | "sitzung" | "bestaetigung" | "verlust"))
            && ereignis.get("verlust").is_none_or(Value::is_string);
        let Some(sid) = ereignis
            .get("sitzung")
            .and_then(Value::as_str)
            .filter(|_| form)
        else {
            return self.ablehnen(nr, &json!({"grund": "loeschen_form"}));
        };
        let Some(k) = self.finde(sid) else {
            return self.ablehnen(nr, &json!({"grund": "sitzung_unbekannt"}));
        };
        let s = &self.sitzungen[k];
        let grund = if s.eintrag.is_none() {
            Some("nicht_loeschbar")
        } else if s.ruht() {
            // Nachtrag 08.12.2026, DI-R6 point 2
            Some("sitzung_ruht")
        } else if !s.ist_beendet() {
            Some("sitzung_laeuft")
        } else if ereignis.get("bestaetigung").and_then(Value::as_str) != Some(sid) {
            Some("bestaetigung_fehlt")
        } else if self
            .sitzungen
            .iter()
            .any(|w| w.angaben.orchestrator.as_deref() == Some(sid) && !w.ist_beendet())
        {
            Some("worker_laeuft")
        } else {
            None
        };
        if let Some(g) = grund {
            return self.ablehnen(nr, &json!({"grund": g}));
        }
        let weg: Vec<String> = self
            .sitzungen
            .iter()
            .filter(|w| {
                w.sid.as_deref() == Some(sid) || w.angaben.orchestrator.as_deref() == Some(sid)
            })
            .filter_map(|w| w.sid.clone())
            .collect();
        // OPEN 62 (Nachtrag 15.12.2026, point 6): before anything goes, the work that only the folder of an agent holds must reach the
        // repository of the person. The call `holen --buendel` runs in a thread of its own; this `Loeschen` answers at once with the interim
        // answer `agent_wird_geholt` and is handled again when the call ended with 0 (a failure ends it with `agent_nicht_geholt`).
        let agenten = self.agenten_am_ende(&weg);
        // the loss the person may accept (decision of the orchestrator, 15.12.2026): only with the identifier of the stand that the
        // service offered last for this session, and only while that stand still holds. An accepted agent is not fetched.
        let verlust = match self.verlust_pruefen(k, sid, ereignis, &agenten) {
            Ok(v) => v,
            Err(grund) => return self.ablehnen(nr, &json!({"grund": grund})),
        };
        match self.holen_pruefen(nr, ereignis, &verlust.zu_holen(&agenten)) {
            HolenStand::Weiter => {}
            HolenStand::Wartet => {
                if !stumm {
                    self.ablehnen(nr, &json!({"grund": crate::git_feld::WIRD_GEHOLT}));
                }
                return;
            }
            HolenStand::Gescheitert => {
                return self.verlust_ablehnen(nr, sid, crate::git_feld::NICHT_GEHOLT, &verlust);
            }
        }
        // DI-E4 points 3 to 5 (Nachtrag 27.11.2026): first the conversations, then the entries; a session with `fortgesetzt_als` has no
        // conversation of its own any more. An error leaves list, Bestand, cores and subscriptions as they are.
        if let Some(wurzel) = self.cfg.lauf.as_ref().and_then(|l| l.gespraeche.clone()) {
            let namen: Vec<String> = self
                .sitzungen
                .iter()
                .filter(|w| w.angaben.fortgesetzt_als.is_none())
                .filter_map(|w| w.sid.clone())
                .filter(|w| weg.contains(w))
                .collect();
            if let Err(grund) = crate::gespraeche::entfernen(&wurzel, &namen) {
                use std::io::Write;
                let _ = writeln!(
                    std::io::stderr(),
                    "wb-dienst: gespraech nicht geloescht: {grund}"
                );
                return self.ablehnen(nr, &json!({"grund": "gespraech_nicht_geloescht"}));
            }
        }
        // OPEN 62 (Nachtrag 15.12.2026, point 9): the end of the life of an agent. For every chosen folder of the sessions that go and that
        // no other session keeps: the anchor in the repository of the person, the folder of the agent and its record. An error leaves list,
        // Bestand, cores and subscriptions as they are, and it is reported with its own code; the branches `zweige/*` stay.
        if let Err(grund) = self.agenten_entfernen(sid, &agenten, &verlust) {
            return self.verlust_ablehnen(nr, sid, grund, &verlust);
        }
        for w in &weg {
            self.sitzung_wegnehmen(w);
        }
        self.liste_und_agenten();
    }

    /// The chosen folders (with the version of their start structure) of the sessions in `weg` that no session outside `weg` still has.
    fn agenten_am_ende(&self, weg: &[String]) -> Vec<(String, u8)> {
        let mut aus: Vec<(String, u8)> = Vec::new();
        for s in self
            .sitzungen
            .iter()
            .filter(|s| s.sid.as_ref().is_some_and(|k| weg.contains(k)))
        {
            let Some(start) = s.angaben.start.as_ref() else {
                continue;
            };
            let fassung = crate::git_feld::fassung_von(start);
            let ordner = &s.angaben.ordner;
            let behalten = self.sitzungen.iter().any(|a| {
                a.sid.as_ref().is_some_and(|k| !weg.contains(k)) && &a.angaben.ordner == ordner
            });
            if !behalten && !aus.iter().any(|(o, _)| o == ordner) {
                aus.push((ordner.clone(), fassung));
            }
        }
        aus
    }

    /// Takes one ended session out of the service (DI-L3 point 5): every subscription on it ends, every connection forgets its raster
    /// number, the number is free (after the numbers never handed out, in the order of the ends), the core and the carrier go.
    /// The loop handles one event at a time: no step waits now, so the indexes of the other sessions may change.
    pub(crate) fn sitzung_wegnehmen(&mut self, sid: &str) {
        let Some(k) = self.finde(sid) else {
            return;
        };
        let s = &self.sitzungen[k];
        if let (Some(nummer), Some(ende)) = (s.nr, s.beendet_als) {
            self.frei_geloescht.push((ende, nummer));
        }
        let nummer = s.nr;
        for b in self.betrachter.values_mut() {
            b.abos.remove(sid);
            if let Some(n) = nummer {
                b.raster.vergessen(n);
            }
        }
        self.entfernt.remove(sid);
        // `Kind::drop`: the child has ended and was collected; the carrier was given back at `Kindende`
        self.sitzungen.remove(k);
    }
}

/// What the check of the work of the agents before the end of their life found (`Dienst::holen_pruefen`).
enum HolenStand {
    /// Nothing to fetch (any more): the deletion goes on.
    Weiter,
    /// A call `holen --buendel` runs and holds the `Loeschen`.
    Wartet,
    /// The work cannot be fetched: `agent_nicht_geholt`.
    Gescheitert,
}

impl Dienst {
    /// The work that only the folder of an agent holds must reach the repository of the person before anything goes. For every agent of
    /// `agenten` whose bundle lies there, a call `holen --buendel` runs in a thread of its own (one per agent) and holds this `Loeschen`
    /// (`ereignis` of the viewer `nr`) until it ended; the end handles it again (`holen_da`).
    fn holen_pruefen(
        &mut self,
        nr: u64,
        ereignis: &Map<String, Value>,
        agenten: &[(String, u8)],
    ) -> HolenStand {
        let mut wartet = false;
        for (ordner, fassung) in agenten {
            match crate::git_feld::nachholen_vorbereiten(&self.cfg, *fassung, ordner, true) {
                Err(()) => return HolenStand::Gescheitert,
                Ok(None) => {}
                Ok(Some(h)) => {
                    let agent = h.agent().to_owned();
                    if self.holen_erledigt.contains(&agent) {
                        continue;
                    }
                    wartet = true;
                    if !self.holen.contains_key(&agent)
                        && !holen_faden(&self.wecker, &self.holen_kinder, h)
                    {
                        return HolenStand::Gescheitert;
                    }
                    let job = self.holen.entry(agent).or_default();
                    if !job.loeschen.iter().any(|(n, _)| *n == nr) {
                        job.loeschen.push((nr, ereignis.clone()));
                    }
                }
            }
        }
        if wartet {
            HolenStand::Wartet
        } else {
            HolenStand::Weiter
        }
    }
}

/// The losses of a `Loeschen` (decision of the orchestrator, 15.12.2026): what would go lost for which agent, the identifier of that
/// stand, and whether this `Loeschen` accepts it.
struct VerlustStand {
    verluste: Vec<crate::git_feld::Verlust>,
    kennung: String,
    angenommen: bool,
}

impl VerlustStand {
    /// The accepted loss of the agent of the chosen folder `ordner`; `None` when this `Loeschen` accepts none for it.
    fn angenommen(&self, ordner: &str) -> Option<&crate::git_feld::Verlust> {
        self.verluste
            .iter()
            .find(|v| self.angenommen && v.gewaehlt == ordner)
    }

    /// The agents of `agenten` whose work is fetched before the end of their life: all but those with an accepted loss.
    fn zu_holen(&self, agenten: &[(String, u8)]) -> Vec<(String, u8)> {
        agenten
            .iter()
            .filter(|(o, _)| self.angenommen(o).is_none())
            .cloned()
            .collect()
    }
}

impl Dienst {
    /// The end of the life of the agents `agenten` of the session `sid` (OPEN 62, Nachtrag 15.12.2026, point 9), in their order. An
    /// agent with an accepted loss goes without its anchor when the repository is gone, and the log gets its line.
    ///
    /// # Errors
    /// The reason of the first agent that does not go; the agents before it are gone.
    fn agenten_entfernen(
        &self,
        sid: &str,
        agenten: &[(String, u8)],
        verlust: &VerlustStand,
    ) -> Result<(), &'static str> {
        for (ordner, fassung) in agenten {
            let angenommen = verlust.angenommen(ordner);
            let ergebnis = if angenommen.is_some() {
                crate::git_feld::agent_entfernen_mit_verlust(&self.cfg, *fassung, ordner)
            } else {
                crate::git_feld::agent_entfernen(&self.cfg, *fassung, ordner)
            };
            if let Err(grund) = ergebnis {
                use std::io::Write;
                let _ = writeln!(
                    std::io::stderr(),
                    "wb-dienst: agent nicht entfernt: {grund}"
                );
                return Err(grund);
            }
            if let Some(v) = angenommen {
                crate::git_feld::log_verlust(sid, v);
            }
        }
        Ok(())
    }

    /// The losses of the agents `agenten` of the session `sid` (index `k`) and whether the field `verlust` of `ereignis` accepts them.
    /// Without the field nothing is accepted.
    ///
    /// # Errors
    /// `verlust_ohne_angebot`: the field stands, but the service offered no stand for this session (the field is never the first step);
    /// `verlust_stand_falsch`: the field names another identifier than the last offer, or the stand is another one now (or there is no
    /// loss any more). Nothing is removed then.
    fn verlust_pruefen(
        &self,
        k: usize,
        sid: &str,
        ereignis: &Map<String, Value>,
        agenten: &[(String, u8)],
    ) -> Result<VerlustStand, &'static str> {
        let verluste: Vec<crate::git_feld::Verlust> = agenten
            .iter()
            .filter_map(|(o, f)| crate::git_feld::verlust_bestimmen(&self.cfg, *f, o))
            .collect();
        let kennung = crate::git_feld::verlust_kennung(sid, &verluste);
        let angenommen = match ereignis.get("verlust").and_then(Value::as_str) {
            None => false,
            Some(feld) => match self.sitzungen[k].angaben.verlust.as_deref() {
                None => return Err(crate::git_feld::VERLUST_OHNE_ANGEBOT),
                Some(angebot) if angebot == feld && feld == kennung && !verluste.is_empty() => true,
                Some(_) => return Err(crate::git_feld::VERLUST_STAND_FALSCH),
            },
        };
        Ok(VerlustStand {
            verluste,
            kennung,
            angenommen,
        })
    }

    /// The refusal `grund` of a `Loeschen` of the session `sid`. When a loss of that reason can be accepted, the answer names what goes
    /// lost and the identifier of the stand in the field `verlust`, and the session keeps that identifier as the offer; the person
    /// accepts it only with a second, own `Loeschen` that names it.
    fn verlust_ablehnen(&mut self, nr: u64, sid: &str, grund: &str, stand: &VerlustStand) {
        let mut antwort = json!({"grund": grund});
        if !stand.angenommen && stand.verluste.iter().any(|v| v.grund == grund) {
            if let Some(k) = self.finde(sid) {
                self.sitzungen[k].angaben.verlust = Some(stand.kennung.clone());
            }
            antwort["verlust"] = crate::git_feld::verlust_feld(&stand.kennung, &stand.verluste);
        }
        self.ablehnen(nr, &antwort);
    }
}

/// Starts the call of `holen` in a thread; its end comes back to the loop as [`Botschaft::Holen`] (the folder of the agent and whether
/// the call ended with 0). `false` when the thread cannot be made.
pub(crate) fn holen_faden(
    wecker: &crate::weck::Wecker,
    kinder: &std::sync::Arc<std::sync::Mutex<Vec<u32>>>,
    holen: crate::git_feld::Holen,
) -> bool {
    let wecker = wecker.clone();
    let kinder = std::sync::Arc::clone(kinder);
    let agent = holen.agent().to_owned();
    std::thread::Builder::new()
        .name("holen".to_owned())
        .spawn(move || {
            let gut = holen.ausfuehren(&kinder).is_ok();
            // the loop is gone (the end of the service): the result goes nowhere
            let _ = wecker.senden(crate::weck::Botschaft::Holen(agent, gut));
        })
        .is_ok()
}

impl Dienst {
    /// The end of a call `holen --buendel` (a message of its thread): a hard end that waited for it gets its reason when the call failed,
    /// and every `Loeschen` that waited for it goes on (with 0) or ends with `agent_nicht_geholt`.
    pub(crate) fn holen_da(&mut self, agent: &str, gut: bool) {
        let Some(job) = self.holen.remove(agent) else {
            return;
        };
        let mut liste = false;
        if let Some(sid) = job.ende.as_deref().filter(|_| !gut)
            && let Some(k) = self.finde(sid)
        {
            let s = &mut self.sitzungen[k];
            if s.grund.is_none() {
                s.grund = Some(crate::git_feld::BUENDEL.to_owned());
                liste = true;
            }
        }
        if gut {
            self.holen_erledigt.insert(agent.to_owned());
        }
        for (nr, ereignis) in job.loeschen {
            if gut {
                self.loeschen_mit(nr, &ereignis, true);
            } else {
                self.ablehnen(nr, &json!({"grund": crate::git_feld::NICHT_GEHOLT}));
            }
        }
        self.holen_erledigt.remove(agent);
        if liste {
            self.liste_und_agenten();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eine_kennung_hat_die_form_von_vertrag_2() {
        for gut in ["s-1", "a", "0", "a.b_c-d", &"a".repeat(64)] {
            assert!(ist_kennung(gut), "{gut}");
        }
        for schlecht in [
            "",
            "A",
            "-a",
            ".a",
            "_a",
            "a b",
            "aä",
            "a/b",
            &"a".repeat(65),
            "S-1",
        ] {
            assert!(!ist_kennung(schlecht), "{schlecht}");
        }
    }

    #[test]
    fn ein_name_hat_1_bis_64_zeichen_ohne_steuerzeichen_und_rand() {
        for gut in [
            "x",
            "Plan ä",
            "a b",
            &"ä".repeat(64),
            "\u{a0}x".trim_start(),
        ] {
            assert!(name_gueltig(gut), "{gut:?}");
        }
        for schlecht in [
            "",
            " x",
            "x ",
            "\tx",
            "x\n",
            "a\u{1f}b",
            "a\u{7f}b",
            "a\u{80}b",
            "a\u{9f}b",
            &"ä".repeat(65),
        ] {
            assert!(!name_gueltig(schlecht), "{schlecht:?}");
        }
        assert!(name_gueltig("a\u{a0}b"), "0xa0 is no control character");
        assert!(name_gueltig("a\u{1f}b".replace('\u{1f}', " ").as_str()));
    }

    #[test]
    fn das_projekt_ist_der_letzte_teil_des_ordners() {
        assert_eq!(projekt_von("/home/a/kunde-x"), "kunde-x");
        assert_eq!(projekt_von("/home/a/kunde-x/"), "kunde-x");
        assert_eq!(projekt_von("/"), "");
        assert_eq!(projekt_von(""), "");
        assert_eq!(projekt_von("/x"), "x");
    }

    #[cfg(unix)]
    #[test]
    fn unter_unix_ist_der_backslash_ein_zeichen_des_namens() {
        assert_eq!(projekt_von("/home/a\\b"), "a\\b");
        assert_eq!(projekt_von("C:\\home\\a"), "C:\\home\\a");
    }

    fn karte(wert: &Value) -> Map<String, Value> {
        wert.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn orchestrator_und_rolle_eines_workers() {
        let w = |e: Value| worker_form(&karte(&e)).map_err(|a| a.grund);
        assert_eq!(w(json!({"art": "Starten", "start": {}})), Ok(None));
        assert_eq!(
            w(json!({"art": "Starten", "orchestrator": "s-1"})),
            Ok(Some(("s-1".to_owned(), ROLLE_VORGABE.to_owned())))
        );
        assert_eq!(
            w(json!({"art": "Starten", "orchestrator": "s-1", "rolle": "pruefer"})),
            Ok(Some(("s-1".to_owned(), "pruefer".to_owned())))
        );
        for falsch in [
            json!({"rolle": "worker"}),
            json!({"orchestrator": "S-1"}),
            json!({"orchestrator": 1}),
            json!({"orchestrator": null}),
            json!({"orchestrator": "s-1", "rolle": "X"}),
            json!({"orchestrator": "s-1", "rolle": null}),
        ] {
            assert_eq!(w(falsch.clone()), Err("start_form".to_owned()), "{falsch}");
        }
    }
}

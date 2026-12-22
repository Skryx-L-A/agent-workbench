//! Pausing, switching off, waking and the inbox of a session (contract, "Nachtrag 08.12.2026: Pausieren, Abschalten, Wecken und
//! Eingang", DI-R1 to DI-R8; decisions E10 and E11 of the surface).
//!
//! A session of `Starten` is `laeuft`, `pausiert`, `aus` or `beendet`. `pausiert` and `aus` are **resting**: the child is ended or
//! ending, the conversation stays continuable under the identifier. Waking is the way of `Fortsetzen` with a new identifier S (`lauf`
//! refuses a second run under the same identifier); S stays out of the list and `Agenten` until it sent the line `laeuft`, then the
//! service folds the resting session P into S at the end of the turn: S takes the place, the name and the workers of P, and P goes like
//! after `Loeschen` without its conversation. The events are the service's own, like `Beenden`: no core sees them.
//!
//! SECURITY: the inbox holds a number only, never a byte of a message; nothing goes into a PTY. Delivery is a frame of the test mode
//! only (DI9); the real way of messages between sessions is OPEN (DI-R7 point 6).

use std::io::Write as _;

use serde_json::{Map, Value, json};

use crate::dienst::Dienst;
use crate::faltungszeile::{self, Faltung};
use crate::meldung::Meldeweg;
use crate::sitzung::Sitzung;
use crate::starten::{Abgelehnt, text_zu};
use crate::verwaltung::{Angaben, EndeArt};

/// The most resting sessions (DI-R2 point 6): they never leave the list (DI-R8 point 3), so the limit keeps list and Bestand finite.
pub(crate) const RUHEND_MAX: usize = 64;
/// The most waiting messages of one session (DI-R7 point 3).
pub(crate) const EINGANG_MAX: u32 = 999;

/// The two states of rest (DI-R1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ruhe {
    /// E10: wakes by itself on `Wecken` and on a direct message.
    Pausiert,
    /// E11: never wakes by itself, only with `Fortsetzen`.
    Aus,
}

impl Ruhe {
    /// The word of the field `zustand`.
    pub(crate) fn wort(self) -> &'static str {
        match self {
            Ruhe::Pausiert => "pausiert",
            Ruhe::Aus => "aus",
        }
    }

    fn aus_wort(wort: &str) -> Option<Self> {
        match wort {
            "pausiert" => Some(Ruhe::Pausiert),
            "aus" => Some(Ruhe::Aus),
            _ => None,
        }
    }
}

/// Why a resting session is woken (DI-R5 point 1): the event `Wecken`, a direct message, or `Fortsetzen`. The line `sitzung.gefaltet`
/// names it (contract 5, section 6.19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Weckgrund {
    /// The click on the line of a paused session (DI-R4).
    Wecken,
    /// A direct message for a paused session (DI-R7 point 3).
    Nachricht,
    /// `Fortsetzen` of a paused or switched off session (DI-L3 point 2).
    Fortsetzen,
}

impl Weckgrund {
    /// The word of the field `grund` of the line.
    pub(crate) fn wort(self) -> &'static str {
        match self {
            Weckgrund::Wecken => "wecken",
            Weckgrund::Nachricht => "nachricht",
            Weckgrund::Fortsetzen => "fortsetzen",
        }
    }
}

/// The failed waking of a resting session (DI-R5 points 6 and 7): the code of the successor and its reason, if it gave one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Weckfehler {
    pub(crate) code: u32,
    pub(crate) grund: Option<String>,
}

impl Weckfehler {
    fn feld(&self) -> Value {
        let mut x = json!({"code": self.code});
        if let Some(g) = &self.grund {
            x["grund"] = json!(g);
        }
        x
    }

    /// The failure of the successor `s` that ended: its code (at most 255, the range of the Bestand) and its reason.
    fn von(s: &Sitzung) -> Self {
        Weckfehler {
            code: s.kind_ende.unwrap_or(0).min(255),
            grund: s.grund.clone(),
        }
    }
}

/// The form of `Pausieren`, `Abschalten` and `Wecken`: exactly `art` and `sitzung`, `sitzung` a text.
fn ziel_von(e: &Map<String, Value>) -> Option<&str> {
    e.get("sitzung")
        .and_then(Value::as_str)
        .filter(|_| e.len() == 2 && e.contains_key("art"))
}

/// The refusal of `Wecken` (DI-R4): `grund`, `code` and a fixed text, like `Fortsetzen`.
fn weck_ablehnung(grund: &str) -> Abgelehnt {
    let text = match grund {
        "wecken_form" => "Wecken hat falsche Form",
        "sitzung_aus" => "Sitzung ist aus",
        "sitzung_beendet" => "Sitzung ist beendet",
        andere => text_zu(andere),
    };
    Abgelehnt {
        grund: grund.to_owned(),
        code: grund.to_owned(),
        text: text.to_owned(),
    }
}

/// The fields of a resting entry of the Bestand (DI-R8 point 2), on the angaben of a session read from it; nothing for another entry.
/// The entry is `beendet` by `Beenden` without a code already (the rest of [`Dienst`]'s reading of the Bestand), so it only gets its
/// state, its inbox and its failed waking.
pub(crate) fn aus_bestand(a: &mut Angaben, x: &Map<String, Value>) {
    let Some(ruhe) = x
        .get("zustand")
        .and_then(Value::as_str)
        .and_then(Ruhe::aus_wort)
    else {
        return;
    };
    a.ruhe = Some(ruhe);
    a.ende = Some(EndeArt::Beenden);
    a.beendet_von_uns = true;
    a.eingang = x
        .get("eingang")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0);
    a.weckfehler = x.get("weckfehler").map(|f| Weckfehler {
        code: f
            .get("code")
            .and_then(Value::as_u64)
            .and_then(|c| u32::try_from(c).ok())
            .unwrap_or(0),
        grund: f.get("grund").and_then(Value::as_str).map(str::to_owned),
    });
}

/// The form of the fields of rest in an entry of the Bestand (DI-R8 point 2): `eingang` a whole number from 1 to 999, `weckfehler` an
/// object with `code` (0 to 255) and at most `grund` (a text). Both may be missing.
pub(crate) fn bestand_form(x: &Map<String, Value>) -> bool {
    let eingang = x.get("eingang").is_none_or(|n| {
        n.as_u64()
            .is_some_and(|n| (1..=u64::from(EINGANG_MAX)).contains(&n))
    });
    let weckfehler = x.get("weckfehler").is_none_or(|f| {
        f.as_object().is_some_and(|f| {
            f.get("code")
                .and_then(Value::as_u64)
                .is_some_and(|c| c <= 255)
                && f.get("grund").is_none_or(Value::is_string)
                && f.keys().all(|k| k == "code" || k == "grund")
        })
    });
    eingang && weckfehler
}

impl Sitzung {
    /// `pausiert` or `aus` (DI-R1).
    pub(crate) fn ruht(&self) -> bool {
        self.angaben.ruhe.is_some()
    }

    /// The fields of a resting session in an entry of the list, of `Agenten` and of the Bestand (DI-R8 points 1 and 2): its state,
    /// no `code`, `grund` or `abgestuerzt`, and `eingang` and `weckfehler` when they exist. Nothing for any other session.
    pub(crate) fn ruhe_felder(&self, x: &mut Value) {
        let Some(ruhe) = self.angaben.ruhe else {
            return;
        };
        x["zustand"] = json!(ruhe.wort());
        if let Some(o) = x.as_object_mut() {
            for k in ["code", "grund", "abgestuerzt"] {
                o.remove(k);
            }
        }
        if self.angaben.eingang > 0 {
            x["eingang"] = json!(self.angaben.eingang);
        }
        if let Some(f) = &self.angaben.weckfehler {
            x["weckfehler"] = f.feld();
        }
    }

    /// DI-R2 point 5: a stored start structure of version 2 and a harness other than `opencode`; the session of `kind` has none.
    fn fortsetzbar(&self) -> bool {
        self.angaben
            .start
            .as_ref()
            .is_some_and(|s| s.get("fassung") != Some(&json!(1)))
            && self.meta[0] != "opencode"
    }

    /// `lauf` of the session sent the line `laeuft` (DI-R5 point 5), also when the service read it only at the end of the child.
    fn hat_laeuft(&self) -> bool {
        self.angaben.lief || self.meldung.as_ref().is_some_and(Meldeweg::laeuft)
    }

    /// The child ended in this run of the service (not an entry of the Bestand that still ran).
    fn endete_hier(&self) -> bool {
        self.kind_ende.is_some()
            && matches!(self.angaben.ende, Some(EndeArt::Selbst | EndeArt::Beenden))
    }
}

impl Dienst {
    /// The number of resting sessions.
    fn ruhende(&self) -> usize {
        self.sitzungen.iter().filter(|s| s.ruht()).count()
    }

    /// The resting predecessor of a session that woke it, with its index; `None` for every other session.
    fn ruhender_vorgaenger(&self, s: &Sitzung) -> Option<usize> {
        let k = self.finde(s.angaben.fortsetzung_von.as_deref()?)?;
        self.sitzungen[k].ruht().then_some(k)
    }

    /// DI-R5 point 4: the successor S that P names (S has an identifier) stays out of the list and `Agenten` until the fold; so does a
    /// successor that ended before its child with a reason of `lauf` (it goes at the end of the turn, point 6). After point 7 it shows.
    pub(crate) fn verborgen(&self, s: &Sitzung) -> bool {
        let Some(p) = self.ruhender_vorgaenger(s).map(|k| &self.sitzungen[k]) else {
            return false;
        };
        if p.angaben.fortgesetzt_als == s.sid {
            s.kind_ende.is_none() || s.hat_laeuft()
        } else {
            s.endete_hier() && s.lauf_endete_vor_dem_kind()
        }
    }

    /// The start of a waking of `k` is on its way: waiting for a measurement or for the authority, or S started and is neither folded
    /// nor ended without `laeuft`.
    fn weckt_gerade(&self, k: usize) -> bool {
        let Some(sid) = self.sitzungen[k].sid.as_deref() else {
            return false;
        };
        // a start for the waking waits for its measurement or for the authority
        let unterwegs = self.wartet_auf_start(sid);
        let folge = self.sitzungen[k]
            .angaben
            .fortgesetzt_als
            .as_deref()
            .and_then(|f| self.finde(f))
            .is_some_and(|f| {
                let s = &self.sitzungen[f];
                s.kind_ende.is_none() || s.hat_laeuft()
            });
        unterwegs || folge
    }

    /// A waking of `k` waits or runs (DI-R3, DI-R4, DI-R5 point 1), or a failed one left `fortgesetzt_als` (point 7).
    fn weckt_schon(&self, k: usize) -> bool {
        let a = &self.sitzungen[k].angaben;
        a.wecken.is_some() || a.fortgesetzt_als.is_some() || self.weckt_gerade(k)
    }

    /// The index of a session for the events of rest: unknown, or the hidden successor of a waking, is `None` (DI-R5 point 4).
    fn ruhe_index(&self, sid: &str) -> Option<usize> {
        self.finde(sid)
            .filter(|k| !self.verborgen(&self.sitzungen[*k]))
    }

    /// `Pausieren` (DI-R2), `Abschalten` (DI-R3) and `Wecken` (DI-R4).
    pub(crate) fn ruhe_ereignis(&mut self, nr: u64, art: &str, e: &Map<String, Value>) {
        match art {
            "Pausieren" => self.ruhen(nr, e, Ruhe::Pausiert),
            "Abschalten" => self.ruhen(nr, e, Ruhe::Aus),
            _ => self.wecken_ereignis(nr, e),
        }
    }

    /// `Pausieren` and `Abschalten`: the checks in the order of the contract, then the state at once and the end of a running child
    /// like `Beenden` (SIGHUP, up to 1 s, SIGKILL; an end by the service).
    fn ruhen(&mut self, nr: u64, e: &Map<String, Value>, ziel: Ruhe) {
        let form = match ziel {
            Ruhe::Pausiert => "pausieren_form",
            Ruhe::Aus => "abschalten_form",
        };
        let Some(sid) = ziel_von(e) else {
            return self.ablehnen(nr, &json!({"grund": form}));
        };
        let Some(k) = self.ruhe_index(sid) else {
            return self.ablehnen(nr, &json!({"grund": "sitzung_unbekannt"}));
        };
        let s = &self.sitzungen[k];
        let laeuft = !s.ruht() && !s.ist_beendet();
        let grund = match (ziel, s.angaben.ruhe) {
            (Ruhe::Pausiert, Some(Ruhe::Pausiert)) => Some("schon_pausiert"),
            (_, Some(Ruhe::Aus)) => Some(if ziel == Ruhe::Aus {
                "schon_aus"
            } else {
                "sitzung_aus"
            }),
            _ if s.ist_beendet() => Some("sitzung_beendet"),
            (Ruhe::Aus, Some(Ruhe::Pausiert)) if self.weckt_schon(k) => Some("schon_fortgesetzt"),
            _ if laeuft && !s.fortsetzbar() => Some("nicht_fortsetzbar"),
            _ if laeuft && self.ruhende() >= RUHEND_MAX => Some("zu_viele_ruhend"),
            _ => None,
        };
        if let Some(g) = grund {
            return self.ablehnen(nr, &json!({"grund": g}));
        }
        let s = &mut self.sitzungen[k];
        s.angaben.ruhe = Some(ziel);
        if laeuft {
            s.angaben.beendet_von_uns = true;
            s.beenden_anstossen();
        }
        self.liste_und_agenten();
    }

    /// `Wecken` (DI-R4): only a paused session wakes; a second `Wecken` while a waking waits or runs changes nothing.
    fn wecken_ereignis(&mut self, nr: u64, e: &Map<String, Value>) {
        let Some(sid) = ziel_von(e) else {
            return self.start_ablehnen(nr, &weck_ablehnung("wecken_form"));
        };
        let Some(k) = self.ruhe_index(sid) else {
            return self.start_ablehnen(nr, &weck_ablehnung("sitzung_unbekannt"));
        };
        let s = &self.sitzungen[k];
        let grund = match s.angaben.ruhe {
            Some(Ruhe::Aus) => Some("sitzung_aus"),
            None if s.ist_beendet() => Some("sitzung_beendet"),
            None => Some("sitzung_laeuft"),
            Some(Ruhe::Pausiert) => None,
        };
        if let Some(g) = grund {
            return self.start_ablehnen(nr, &weck_ablehnung(g));
        }
        if !self.weckt_schon(k) {
            let a = &mut self.sitzungen[k].angaben;
            a.wecken = Some(nr);
            a.weckgrund = Some(Weckgrund::Wecken);
        }
    }

    /// `Fortsetzen` of a resting session (DI-R5 point 1): the checks of DI-L3 point 2, where a resting session never runs and
    /// `schon_fortgesetzt` means that a waking waits or runs. The waking starts at the end of the turn ([`Self::ruhe_runde`]).
    pub(crate) fn ruhe_fortsetzen(&mut self, nr: u64, k: usize) {
        let grund = if self.weckt_schon(k) {
            Some("schon_fortgesetzt")
        } else if !self.sitzungen[k].fortsetzbar() {
            Some("nicht_fortsetzbar")
        } else {
            None
        };
        if let Some(g) = grund {
            return self.start_ablehnen(nr, &Abgelehnt::fest(g));
        }
        let a = &mut self.sitzungen[k].angaben;
        a.wecken = Some(nr);
        a.weckgrund = Some(Weckgrund::Fortsetzen);
    }

    /// `Beenden` of a resting session (DI-R6 point 1): it becomes `beendet`; a waiting waking and the inbox go. While a waking runs:
    /// `schon_fortgesetzt`; while its child still ends: `sitzung_endet` (it would show `laeuft` again until its end).
    pub(crate) fn ruhe_beenden(&mut self, nr: u64, k: usize) {
        let grund = if self.weckt_gerade(k) {
            Some("schon_fortgesetzt")
        } else if self.sitzungen[k].kind_ende.is_none() {
            Some("sitzung_endet")
        } else {
            None
        };
        if let Some(g) = grund {
            return self.ablehnen(nr, &json!({"grund": g}));
        }
        let a = &mut self.sitzungen[k].angaben;
        a.ruhe = None;
        a.eingang = 0;
        a.wecken = None;
        a.weckgrund = None;
        a.weckfehler = None;
        a.ende = Some(EndeArt::Beenden);
        a.beendet_von_uns = true;
        // P26: it counts as ended now, with the place of the end of its child
        self.beendete_begrenzen(k);
        self.liste_und_agenten();
    }

    /// The frame `Eingang` of the test mode (DI-R7 points 2 and 3), its payload read as JSON already.
    pub(crate) fn eingang_rahmen(&mut self, nr: u64, wert: &Value) {
        let form = wert.as_object().filter(|o| o.len() == 2).and_then(|o| {
            let sid = o.get("sitzung")?.as_str()?;
            let art = o.get("art")?.as_str()?;
            matches!(art, "direkt" | "info").then_some((sid, art == "direkt"))
        });
        let Some((sid, direkt)) = form else {
            return self.fehler(nr, "eingang_ungueltig");
        };
        let Some(k) = self.ruhe_index(sid) else {
            return self.ablehnen(nr, &json!({"grund": "sitzung_unbekannt"}));
        };
        let s = &self.sitzungen[k];
        if s.ist_beendet() {
            return self.ablehnen(nr, &json!({"grund": "sitzung_beendet"}));
        }
        let Some(ruhe) = s.angaben.ruhe else {
            // a running session: the message would go to it at once (OPEN, DI-R7 point 6), the number stays 0
            return;
        };
        if s.angaben.eingang >= EINGANG_MAX {
            return self.ablehnen(nr, &json!({"grund": "eingang_voll"}));
        }
        // E10: only a direct message wakes a paused session; E11: nothing wakes a switched off one
        let wecken = ruhe == Ruhe::Pausiert && direkt && !self.weckt_schon(k);
        let a = &mut self.sitzungen[k].angaben;
        a.eingang += 1;
        if wecken {
            a.wecken = Some(nr);
            a.weckgrund = Some(Weckgrund::Nachricht);
        }
        self.liste_und_agenten();
    }

    /// The step of rest at the end of a turn of the loop, when no step waits (the indexes of the sessions change): start the wakings
    /// whose child has ended (DI-R5 points 2 and 3), fold every successor that sent `laeuft` (point 5), and record the failed wakings
    /// (points 6 and 7). After a change the list goes to everyone, `Agenten` behind it when the workers changed, then the Bestand.
    pub(crate) fn ruhe_runde(&mut self) {
        if self.cfg.lauf.is_none() {
            return;
        }
        let startklar: Vec<(String, u64)> = self
            .sitzungen
            .iter()
            .filter(|s| s.ruht() && s.kind_ende.is_some())
            .filter_map(|s| Some((s.sid.clone()?, s.angaben.wecken?)))
            .collect();
        for (sid, nr) in startklar {
            self.aufwachen(&sid, nr);
        }
        let mut geaendert = false;
        let paare: Vec<(String, String)> = self
            .sitzungen
            .iter()
            .filter_map(|s| {
                let p = &self.sitzungen[self.ruhender_vorgaenger(s)?];
                Some((p.sid.clone()?, s.sid.clone()?))
            })
            .collect();
        for (p, s) in paare {
            geaendert |= self.nachfolger_pruefen(&p, &s);
        }
        if geaendert {
            self.liste_und_agenten();
        }
    }

    /// Starts the waking of the resting session `sid` for the viewer `nr` on the way of `Fortsetzen` (DI-R5 point 3): its stored start
    /// structure, its orchestrator and its role, a new identifier. A refusal of the way goes to `nr`; then the session is as before.
    fn aufwachen(&mut self, sid: &str, nr: u64) {
        let Some(k) = self.finde(sid) else {
            return;
        };
        self.sitzungen[k].angaben.wecken = None;
        // a structure that cannot be continued (an entry of the Bestand may carry one) never starts: the checks of DI-L3 point 2
        let s = &self.sitzungen[k];
        let Some(start) = s.angaben.start.clone().filter(|_| s.fortsetzbar()) else {
            return self.start_ablehnen(nr, &Abgelehnt::fest("nicht_fortsetzbar"));
        };
        let worker = s
            .angaben
            .orchestrator
            .clone()
            .map(|o| (o, s.angaben.rolle.clone().unwrap_or_default()));
        self.starten_mit(nr, &start, Ok(worker), Some(sid));
    }

    /// One pair of a resting session `p` and a session `s` that continues it: fold after `laeuft`, record a failure. Whether the list
    /// changed.
    fn nachfolger_pruefen(&mut self, p: &str, s: &str) -> bool {
        let (Some(pk), Some(sk)) = (self.finde(p), self.finde(s)) else {
            return false;
        };
        let nachfolger = &self.sitzungen[sk];
        let benannt = self.sitzungen[pk].angaben.fortgesetzt_als.as_deref() == Some(s);
        if benannt && nachfolger.hat_laeuft() {
            self.falten(p, s);
            return true;
        }
        if !nachfolger.endete_hier() || nachfolger.hat_laeuft() {
            return false;
        }
        let fehler = Some(Weckfehler::von(nachfolger));
        if !benannt && nachfolger.lauf_endete_vor_dem_kind() {
            // point 6: `lauf` ended before the child; the conversation is still that of P, S goes without ever being in the list
            self.sitzungen[pk].angaben.weckfehler = fehler;
            self.sitzung_wegnehmen(s);
            return true;
        }
        if benannt && self.sitzungen[pk].angaben.weckfehler != fehler {
            // point 7 (fail closed): open whether a child ran; P keeps `fortgesetzt_als`, S shows as `beendet`
            self.sitzungen[pk].angaben.weckfehler = fehler;
            return true;
        }
        false
    }

    /// DI-R5 point 5: S takes the place and the name of P, the workers and the continuations of P point to S, the inbox of P counts as
    /// handed over, and P goes like after `Loeschen` without its conversation. One line on stderr names the two identifiers; with
    /// `lauf.protokoll` the line `sitzung.gefaltet` goes into the chain as well (contract 5, section 6.19).
    fn falten(&mut self, p: &str, s: &str) {
        let Some(stelle) = self.finde(p) else {
            return;
        };
        let name = self.sitzungen[stelle].angaben.name.clone();
        let grund = self.sitzungen[stelle].angaben.weckgrund;
        let eingang = self.sitzungen[stelle].angaben.eingang;
        for x in &mut self.sitzungen {
            let a = &mut x.angaben;
            if a.orchestrator.as_deref() == Some(p) {
                a.orchestrator = Some(s.to_owned());
            }
            if a.fortgesetzt_als.as_deref() == Some(p) {
                a.fortgesetzt_als = Some(s.to_owned());
            }
        }
        self.sitzung_wegnehmen(p);
        let Some(k) = self.finde(s) else {
            return;
        };
        let mut neu = self.sitzungen.remove(k);
        neu.angaben.name = name;
        neu.angaben.eingang = 0;
        let ort = stelle.min(self.sitzungen.len());
        self.sitzungen.insert(ort, neu);
        let _ = writeln!(std::io::stderr(), "wb-dienst: gefaltet {p} {s}");
        // the place the viewers see: the sessions before S that the list shows (it holds no session without an identifier, none that
        // P26 dropped and none that is still hidden)
        let platz = self.sitzungen[..ort]
            .iter()
            .filter(|x| {
                x.sid
                    .as_ref()
                    .is_some_and(|sid| !self.entfernt.contains(sid))
                    && !self.verborgen(x)
            })
            .count();
        self.faltung_protokollieren(&Faltung {
            alt: p,
            neu: s,
            grund,
            platz,
            eingang,
        });
    }

    /// Writes the line `sitzung.gefaltet` into the chain of `lauf.protokoll`, when the run has one. The fold does not wait for the line:
    /// it only changes names and places, grants nothing, and a failed fold would leave the successor out of the list for good. A line
    /// that cannot be written leaves one more line on stderr with the code (contract, Nachtrag 21.12.2026).
    fn faltung_protokollieren(&self, faltung: &Faltung<'_>) {
        let Some(ordner) = self.cfg.lauf.as_ref().and_then(|l| l.protokoll.as_deref()) else {
            return;
        };
        if let Err(code) = faltungszeile::schreiben(ordner, faltung, crate::stelle::wanduhr_ms()) {
            let _ = writeln!(
                std::io::stderr(),
                "wb-dienst: sitzung.gefaltet nicht geschrieben: {code}"
            );
        }
    }

    /// A start for a waking of `sid` waits for its measurement or for the authority (DI-R5 point 3).
    fn wartet_auf_start(&self, sid: &str) -> bool {
        self.messend
            .values()
            .map(|m| m.alt.as_deref())
            .chain(self.wartend.values().map(|w| w.alt.as_deref()))
            .any(|alt| alt == Some(sid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn karte(wert: &Value) -> Map<String, Value> {
        wert.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn the_events_of_rest_have_exactly_art_and_sitzung() {
        let z = |e: Value| ziel_von(&karte(&e)).map(str::to_owned);
        assert_eq!(
            z(json!({"art": "Pausieren", "sitzung": "s-1"})).as_deref(),
            Some("s-1")
        );
        for falsch in [
            json!({"art": "Pausieren"}),
            json!({"art": "Pausieren", "sitzung": 1}),
            json!({"art": "Pausieren", "sitzung": null}),
            json!({"art": "Pausieren", "sitzung": "s-1", "x": 1}),
            json!({"sitzung": "s-1", "x": 1}),
        ] {
            assert_eq!(z(falsch.clone()), None, "{falsch}");
        }
    }

    #[test]
    fn a_refusal_of_wecken_carries_grund_code_and_a_fixed_text() {
        for (grund, text) in [
            ("wecken_form", "Wecken hat falsche Form"),
            ("sitzung_aus", "Sitzung ist aus"),
            ("sitzung_beendet", "Sitzung ist beendet"),
            ("sitzung_laeuft", "Sitzung läuft"),
            ("sitzung_unbekannt", "Sitzung unbekannt"),
        ] {
            assert_eq!(
                weck_ablehnung(grund).nutzlast(),
                json!({"grund": grund, "code": grund, "text": text})
            );
        }
    }

    #[test]
    fn the_bestand_takes_the_fields_of_rest_only_in_their_range() {
        let f = |x: Value| bestand_form(&karte(&x));
        assert!(f(json!({})));
        assert!(f(json!({"eingang": 1, "weckfehler": {"code": 0}})));
        assert!(f(
            json!({"eingang": 999, "weckfehler": {"code": 255, "grund": "lauf.x"}})
        ));
        for falsch in [
            json!({"eingang": 0}),
            json!({"eingang": 1000}),
            json!({"eingang": "1"}),
            json!({"eingang": 1.5}),
            json!({"weckfehler": {"code": 256}}),
            json!({"weckfehler": {}}),
            json!({"weckfehler": {"code": 1, "grund": 1}}),
            json!({"weckfehler": {"code": 1, "x": 1}}),
            json!({"weckfehler": 1}),
        ] {
            assert!(!f(falsch.clone()), "{falsch}");
        }
    }

    #[test]
    fn an_entry_of_the_bestand_rests_only_with_its_state() {
        let mut a = Angaben::default();
        aus_bestand(&mut a, &karte(&json!({"zustand": "beendet", "eingang": 3})));
        assert_eq!((a.ruhe, a.eingang), (None, 0));
        aus_bestand(
            &mut a,
            &karte(
                &json!({"zustand": "pausiert", "eingang": 3, "weckfehler": {"code": 69, "grund": "lauf.x"}}),
            ),
        );
        assert_eq!(a.ruhe, Some(Ruhe::Pausiert));
        assert_eq!(a.eingang, 3);
        assert_eq!(a.ende, Some(EndeArt::Beenden));
        assert_eq!(
            a.weckfehler,
            Some(Weckfehler {
                code: 69,
                grund: Some("lauf.x".to_owned())
            })
        );
        let mut b = Angaben::default();
        aus_bestand(&mut b, &karte(&json!({"zustand": "aus"})));
        assert_eq!(
            (b.ruhe, b.eingang, b.weckfehler),
            (Some(Ruhe::Aus), 0, None)
        );
    }

    #[test]
    fn the_failure_of_a_waking_names_code_and_reason() {
        assert_eq!(
            Weckfehler {
                code: 69,
                grund: Some("lauf.fortsetzung_fehlt".to_owned())
            }
            .feld(),
            json!({"code": 69, "grund": "lauf.fortsetzung_fehlt"})
        );
        assert_eq!(
            Weckfehler {
                code: 3,
                grund: None
            }
            .feld(),
            json!({"code": 3})
        );
    }
}

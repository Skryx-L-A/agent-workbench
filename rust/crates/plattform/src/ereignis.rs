//! The protocol lines of the platform service in the Windows Application log, source `wb-plattform` (contract
//! `windows-einschluss`, section "Ereignisprotokoll des Plattformdienstes"; decision of the orchestrator, 03.12.2026). Pure: which
//! line, which id, which type, and the flood brake. The system part writes each [`Ereignis`] with
//! `dienstrahmen::sys::protokoll_ereignis_von`.
//!
//! A line holds only a code, an op and numbers. It is built from fixed words of this crate and numbers, never from text of a
//! request: no path, no SID, no PID, no session, no folder key, no name and no contents, since every logged-in user reads the log.

use std::time::{Duration, Instant};

use crate::antwort::Code;
use crate::form::Op;

/// The id of a stage-12 rejection with its measured values (unchanged).
pub const ID_STUFE12: u32 = 12;
/// The id of the line of a poisoned lock (alt: 12, like stage 12). 70 is its exit code.
pub const ID_VERGIFTET: u32 = 70;
/// The id of a collective line of suppressed lines.
pub const ID_UNTERDRUECKT: u32 = 99;

/// The length of a window of the flood brake.
pub const FENSTER: Duration = Duration::from_secs(60);
/// The most lines of one code per window.
pub const JE_CODE: u32 = 6;
/// The most lines of all codes together per window.
pub const GESAMT: u32 = 30;

/// The type of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schwere {
    /// `EVENTLOG_WARNING_TYPE`.
    Warnung,
    /// `EVENTLOG_ERROR_TYPE`.
    Fehler,
}

/// One event: its id, its type and its one insertion string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ereignis {
    /// The event id.
    pub id: u32,
    /// The type.
    pub schwere: Schwere,
    /// The line.
    pub text: String,
}

/// The fixed id of the refusal with `code`, 101 to 118. The table is fixed in the contract; a new stage gets a new id and never
/// moves the others, so the id is not derived from the stage.
#[must_use]
pub fn id(code: Code) -> u32 {
    match code {
        Code::ZuGross => 101,
        Code::JsonUngueltig => 102,
        Code::OpUnbekannt => 103,
        Code::SchluesselUnbekannt => 104,
        Code::SchluesselFehlt => 105,
        Code::TypFalsch => 106,
        Code::Form => 107,
        Code::Grenze => 108,
        Code::ProjektUnbekannt => 109,
        Code::SitzungBesteht => 110,
        Code::SitzungUnbekannt => 111,
        Code::ProzessFalsch => 112,
        Code::PortFremd => 113,
        Code::LaufLebt => 114,
        Code::PeerUnbekannt => 115,
        Code::HelferFehlt => 116,
        Code::AusnahmeBleibt => 117,
        Code::Intern => 118,
    }
}

/// The type of the refusal with `code`: `dienst.intern` is an error of the service, every other code a warning.
#[must_use]
pub fn schwere(code: Code) -> Schwere {
    if code == Code::Intern {
        Schwere::Fehler
    } else {
        Schwere::Warnung
    }
}

/// The line of one refusal: `dienst.port_fremd op=lauf_start stufe=13`; `op=-` when the request did not pass stage 3 or the
/// caller could not be measured.
#[must_use]
pub fn zeile(code: Code, op: Option<Op>) -> String {
    format!(
        "{} op={} stufe={}",
        code.text(),
        op.map_or("-", Op::text),
        code.stufe()
    )
}

/// The event of one refusal, without the brake.
#[must_use]
pub fn abweisung(code: Code, op: Option<Op>) -> Ereignis {
    Ereignis {
        id: id(code),
        schwere: schwere(code),
        text: zeile(code, op),
    }
}

/// The event of the poisoned lock: id 70, an error, the line [`crate::kern::VERGIFTET_ZEILE`].
#[must_use]
pub fn vergiftet() -> Ereignis {
    Ereignis {
        id: ID_VERGIFTET,
        schwere: Schwere::Fehler,
        text: crate::kern::VERGIFTET_ZEILE.to_owned(),
    }
}

/// The collective line: `dienst.port_fremd unterdrueckt=7 fenster=60s`, or `alle unterdrueckt=7 fenster=60s`.
fn sammel(wer: &str, anzahl: u32) -> Ereignis {
    Ereignis {
        id: ID_UNTERDRUECKT,
        schwere: Schwere::Warnung,
        text: format!("{wer} unterdrueckt={anzahl} fenster={}s", FENSTER.as_secs()),
    }
}

/// The flood brake: at most [`JE_CODE`] lines per code and [`GESAMT`] lines in all per fixed window of [`FENSTER`]. A window
/// starts with the first refusal after the end of the last one. A suppressed refusal is counted: for its code when the cap of the
/// code held it back, under `alle` when the cap of all codes did. The first line of a code in a later window comes after a
/// collective line of its count, and the count under `alle` comes before the first line of any code in a later window. A
/// collective line counts against no cap. There is no timer: a count waits for the next refusal that is written.
#[derive(Debug, Default)]
pub struct Bremse {
    /// The start of the current window; `None` before the first refusal.
    beginn: Option<Instant>,
    /// The lines of each code in the current window, by its place in [`Code::ALLE`].
    je_code: [u32; 18],
    /// The lines of all codes in the current window.
    gesamt: u32,
    /// The suppressed refusals of each code not yet reported.
    weg_je_code: [u32; 18],
    /// The refusals the cap of all codes suppressed, not yet reported.
    weg_alle: u32,
}

/// The place of `code` in [`Code::ALLE`].
fn platz(code: Code) -> usize {
    usize::from(code.stufe() - 1)
}

impl Bremse {
    /// The events to write for one refusal with `code` and `op` at `jetzt`: none when the brake holds it back, otherwise first
    /// the waiting collective lines, then the line of the refusal.
    pub fn melden(&mut self, jetzt: Instant, code: Code, op: Option<Op>) -> Vec<Ereignis> {
        match self.beginn {
            Some(b) if jetzt.saturating_duration_since(b) < FENSTER => {}
            _ => {
                self.beginn = Some(jetzt);
                self.je_code = [0; 18];
                self.gesamt = 0;
            }
        }
        let i = platz(code);
        if self.je_code[i] >= JE_CODE {
            self.weg_je_code[i] += 1;
            return Vec::new();
        }
        if self.gesamt >= GESAMT {
            self.weg_alle += 1;
            return Vec::new();
        }
        let mut aus = Vec::new();
        if self.weg_alle > 0 {
            aus.push(sammel("alle", self.weg_alle));
            self.weg_alle = 0;
        }
        if self.weg_je_code[i] > 0 {
            aus.push(sammel(code.text(), self.weg_je_code[i]));
            self.weg_je_code[i] = 0;
        }
        self.je_code[i] += 1;
        self.gesamt += 1;
        aus.push(abweisung(code, op));
        aus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NICHTS: Vec<Ereignis> = Vec::new();

    fn texte(e: &[Ereignis]) -> Vec<&str> {
        e.iter().map(|e| e.text.as_str()).collect()
    }

    #[test]
    fn die_feste_tabelle_der_ids() {
        let ids: Vec<u32> = Code::ALLE.iter().map(|c| id(*c)).collect();
        assert_eq!(ids, (101..=118).collect::<Vec<u32>>());
        assert_eq!(id(Code::PortFremd), 113);
        assert_eq!(id(Code::ProzessFalsch), 112);
        assert_eq!(id(Code::Intern), 118);
        assert_eq!((ID_STUFE12, ID_VERGIFTET, ID_UNTERDRUECKT), (12, 70, 99));
        // no id of a refusal meets a fixed id
        for c in Code::ALLE {
            assert!(![ID_STUFE12, ID_VERGIFTET, ID_UNTERDRUECKT].contains(&id(c)));
        }
    }

    #[test]
    fn nur_intern_ist_ein_fehler() {
        for c in Code::ALLE {
            let soll = if c == Code::Intern {
                Schwere::Fehler
            } else {
                Schwere::Warnung
            };
            assert_eq!(schwere(c), soll, "{c:?}");
        }
    }

    #[test]
    fn die_zeile_traegt_nur_code_und_op() {
        assert_eq!(
            zeile(Code::PortFremd, Some(Op::LaufStart)),
            "dienst.port_fremd op=lauf_start stufe=13"
        );
        assert_eq!(
            zeile(Code::OpUnbekannt, None),
            "dienst.op_unbekannt op=- stufe=3"
        );
        assert_eq!(
            abweisung(Code::Intern, Some(Op::Peer)),
            Ereignis {
                id: 118,
                schwere: Schwere::Fehler,
                text: "dienst.intern op=peer stufe=18".to_owned()
            }
        );
        // every line of every code and op: only small letters, digits, `.`, `_`, `=`, `-` and spaces; no path, SID or name can
        // stand in it
        let ops = Op::ALLE.iter().map(|o| Some(*o)).chain([None]);
        for op in ops {
            for c in Code::ALLE {
                let z = zeile(c, op);
                assert!(
                    z.bytes().all(|b| b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || b"._=- ".contains(&b)),
                    "{z}"
                );
                assert!(z.starts_with("dienst."), "{z}");
                assert!(
                    !z.contains("s-1-") && !z.contains('\\') && !z.contains(':'),
                    "{z}"
                );
            }
        }
    }

    #[test]
    fn die_vergiftung_hat_id_70_als_fehler() {
        assert_eq!(
            vergiftet(),
            Ereignis {
                id: 70,
                schwere: Schwere::Fehler,
                text: "kern vergiftet exit=70".to_owned()
            }
        );
    }

    #[test]
    fn sechs_je_code_dann_die_sammelzeile_im_naechsten_fenster() {
        let t0 = Instant::now();
        let mut b = Bremse::default();
        for n in 0..6 {
            let e = b.melden(
                t0 + Duration::from_secs(n),
                Code::PortFremd,
                Some(Op::LaufStart),
            );
            assert_eq!(
                texte(&e),
                ["dienst.port_fremd op=lauf_start stufe=13"],
                "{n}"
            );
            assert_eq!(e[0].id, 113);
        }
        // the seventh to ninth in the same window: nothing
        for n in 6..9 {
            assert_eq!(
                b.melden(t0 + Duration::from_secs(n), Code::PortFremd, None),
                NICHTS
            );
        }
        // another code still passes
        assert_eq!(
            texte(&b.melden(t0 + Duration::from_secs(10), Code::Form, None)),
            ["dienst.form op=- stufe=7"]
        );
        // 59.999 s after the start of the window: still the same window
        assert_eq!(
            b.melden(t0 + Duration::from_millis(59_999), Code::PortFremd, None),
            NICHTS
        );
        // 60 s after: a new window, first the collective line of 4, then the line
        let e = b.melden(t0 + FENSTER, Code::PortFremd, Some(Op::LaufStart));
        assert_eq!(
            texte(&e),
            [
                "dienst.port_fremd unterdrueckt=4 fenster=60s",
                "dienst.port_fremd op=lauf_start stufe=13"
            ]
        );
        assert_eq!(
            (e[0].id, e[0].schwere, e[1].id),
            (99, Schwere::Warnung, 113)
        );
        // the count is reported once
        let e = b.melden(t0 + FENSTER, Code::PortFremd, None);
        assert_eq!(texte(&e), ["dienst.port_fremd op=- stufe=13"]);
    }

    #[test]
    fn die_sammelzeile_zaehlt_gegen_keine_grenze() {
        let t0 = Instant::now();
        let mut b = Bremse::default();
        for _ in 0..7 {
            b.melden(t0, Code::Grenze, None);
        }
        // next window: the collective line and six lines pass, the seventh not
        let t1 = t0 + FENSTER;
        let mut zeilen = 0;
        for _ in 0..7 {
            zeilen += b.melden(t1, Code::Grenze, None).len();
        }
        assert_eq!(zeilen, 7);
    }

    #[test]
    fn dreissig_ueber_alle_codes_dann_alle_unterdrueckt() {
        let t0 = Instant::now();
        let mut b = Bremse::default();
        // five codes with six lines each: 30 lines
        let codes = [
            Code::ZuGross,
            Code::JsonUngueltig,
            Code::OpUnbekannt,
            Code::SchluesselUnbekannt,
            Code::SchluesselFehlt,
        ];
        let mut zeilen = 0;
        for c in codes {
            for _ in 0..6 {
                zeilen += b.melden(t0, c, None).len();
            }
        }
        assert_eq!(zeilen, 30);
        // a sixth code: held back by the cap of all codes, counted under `alle`
        assert_eq!(b.melden(t0, Code::TypFalsch, None), NICHTS);
        assert_eq!(b.melden(t0, Code::Form, None), NICHTS);
        // a code at its own cap counts for the code, not under `alle`
        assert_eq!(b.melden(t0, Code::ZuGross, None), NICHTS);
        // next window, another code: first `alle`, then its line; the count of `dienst.zu_gross` waits for its code
        let t1 = t0 + Duration::from_secs(61);
        assert_eq!(
            texte(&b.melden(t1, Code::Intern, None)),
            [
                "alle unterdrueckt=2 fenster=60s",
                "dienst.intern op=- stufe=18"
            ]
        );
        assert_eq!(
            texte(&b.melden(t1, Code::ZuGross, None)),
            [
                "dienst.zu_gross unterdrueckt=1 fenster=60s",
                "dienst.zu_gross op=- stufe=1"
            ]
        );
        assert_eq!(
            texte(&b.melden(t1, Code::TypFalsch, None)),
            ["dienst.typ_falsch op=- stufe=6"]
        );
    }

    #[test]
    fn das_fenster_beginnt_mit_der_ersten_abweisung_nach_seinem_ende() {
        let t0 = Instant::now();
        let mut b = Bremse::default();
        for _ in 0..6 {
            b.melden(t0, Code::Form, None);
        }
        // 90 s later: a new window from there, not from t0 + 60 s
        let t1 = t0 + Duration::from_secs(90);
        for _ in 0..6 {
            assert_eq!(b.melden(t1, Code::Form, None).len(), 1);
        }
        // at t0 + 120 s (only 30 s after t1): still the window of t1
        assert_eq!(
            b.melden(t0 + Duration::from_secs(120), Code::Form, None),
            NICHTS
        );
        assert_eq!(b.melden(t1 + FENSTER, Code::Form, None).len(), 2);
    }

    #[test]
    fn eine_uhr_die_zurueckgeht_beginnt_ein_neues_fenster_nicht() {
        let frueher = Instant::now();
        let t0 = frueher + Duration::from_secs(100);
        let mut b = Bremse::default();
        for _ in 0..6 {
            b.melden(t0, Code::Form, None);
        }
        // an earlier instant (another thread read the clock first): the same window
        assert_eq!(
            b.melden(frueher + Duration::from_secs(95), Code::Form, None),
            NICHTS
        );
    }

    #[test]
    fn hundert_in_folge_ergeben_sechs_zeilen_und_eine_sammelzeile() {
        let t0 = Instant::now();
        let mut b = Bremse::default();
        let mut alle = Vec::new();
        for _ in 0..100 {
            alle.extend(b.melden(t0, Code::ProzessFalsch, Some(Op::LaufStart)));
        }
        assert_eq!(alle.len(), 6);
        let e = b.melden(t0 + FENSTER, Code::ProzessFalsch, Some(Op::LaufStart));
        assert_eq!(
            texte(&e),
            [
                "dienst.prozess_falsch unterdrueckt=94 fenster=60s",
                "dienst.prozess_falsch op=lauf_start stufe=12"
            ]
        );
    }
}

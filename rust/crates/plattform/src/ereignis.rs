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
use crate::wfp;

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

/// Where a `dienst.intern` of the core came from (finding W16, 09.12.2026): the answer stays `dienst.intern`, only the line of
/// event 118 names the source, so that a failure in the field can be told apart. Only fixed words and numbers: no SID, no path
/// and no name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quelle {
    /// A failed run at the filter engine: its step and the code of the system.
    Engine(wfp::Fehler),
    /// The SID of the project could not be formed.
    ProjektSid,
    /// The lock of the state is poisoned.
    Stand,
    /// The helper answered, but not with the expected word.
    Helfer,
}

impl Quelle {
    /// The words of the source in the line: `quelle=engine schritt=sperre_v4 code=0x80320005`, or `quelle=projekt_sid`. The
    /// code has eight upper hex digits, like the line of event 130.
    #[must_use]
    pub fn text(self) -> String {
        match self {
            Quelle::Engine(f) => format!(
                "quelle=engine schritt={} code=0x{:08X}",
                f.schritt.text(),
                f.code
            ),
            Quelle::ProjektSid => "quelle=projekt_sid".to_owned(),
            Quelle::Stand => "quelle=stand".to_owned(),
            Quelle::Helfer => "quelle=helfer".to_owned(),
        }
    }
}

/// The line of one refusal: `dienst.port_fremd op=lauf_start stufe=13`; `op=-` when the request did not pass stage 3 or the
/// caller could not be measured.
#[must_use]
pub fn zeile(code: Code, op: Option<Op>) -> String {
    zeile_mit(code, op, None)
}

/// [`zeile`] with the source of a `dienst.intern` at its end: `dienst.intern op=projekt_neu stufe=18 quelle=engine
/// schritt=sperre_v4 code=0x80320005`. Without a source, and for every other code, the line is the one of [`zeile`]: a source
/// the core noted for an error it handled itself never stands in the line of another code.
#[must_use]
pub fn zeile_mit(code: Code, op: Option<Op>, quelle: Option<Quelle>) -> String {
    let mut z = format!(
        "{} op={} stufe={}",
        code.text(),
        op.map_or("-", Op::text),
        code.stufe()
    );
    if let Some(q) = quelle.filter(|_| code == Code::Intern) {
        z.push(' ');
        z.push_str(&q.text());
    }
    z
}

/// The event of one refusal, without the brake.
#[must_use]
pub fn abweisung(code: Code, op: Option<Op>) -> Ereignis {
    abweisung_mit(code, op, None)
}

/// [`abweisung`] with the source of a `dienst.intern` ([`zeile_mit`]).
#[must_use]
pub fn abweisung_mit(code: Code, op: Option<Op>, quelle: Option<Quelle>) -> Ereignis {
    Ereignis {
        id: id(code),
        schwere: schwere(code),
        text: zeile_mit(code, op, quelle),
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

/// The id of the line of a permission that stays after the end of its run (contract, network boundary per `AppContainer` SID,
/// point 22). It is no refusal and has no stage, so it lies outside 101 to 118.
pub const ID_ERLAUBNIS_BLEIBT: u32 = 130;
/// The most permissions of one run: four ports, each with the pair V4 and V6 ([`crate::wfp::erlaubnisse`]).
pub const ERLAUBNISSE_JE_LAUF: usize = 8;

/// What ended the run whose permissions stay: the request `lauf_ende` or the emptying of its job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anlass {
    /// The request `lauf_ende`.
    LaufEnde,
    /// The emptying of the job.
    JobLeer,
}

impl Anlass {
    /// The word of the line.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Anlass::LaufEnde => "lauf_ende",
            Anlass::JobLeer => "job_leer",
        }
    }
}

/// The line of event 130: `erlaubnis_bleibt anlass=lauf_ende rest=2 fehler=0x80070005`, a warning. `rest` is the number of the
/// permissions of the run that still stand after the failed delete, `fehler` the code of the first failed call of the engine,
/// eight upper hex digits. Only fixed words and numbers: no SID, no path, no name, no session and no key of a filter. `None`
/// when nothing stands (`rest` 0) or `rest` is above [`ERLAUBNISSE_JE_LAUF`], which no run has. The flood brake does not hold
/// this line: the core writes it at most once per run, at its end, and a run needs a `lauf_start` that passed.
#[must_use]
pub fn erlaubnis_bleibt(anlass: Anlass, rest: usize, fehler: u32) -> Option<Ereignis> {
    (1..=ERLAUBNISSE_JE_LAUF).contains(&rest).then(|| Ereignis {
        id: ID_ERLAUBNIS_BLEIBT,
        schwere: Schwere::Warnung,
        text: format!(
            "erlaubnis_bleibt anlass={} rest={rest} fehler=0x{fehler:08X}",
            anlass.text()
        ),
    })
}

/// The id of the line of a `firewallapi.dll` that cannot be loaded from System32 (contract, addendum "DLL-Suche im Dienstweg",
/// point 3). It is no refusal and has no stage, so it lies outside 101 to 118, like 130.
pub const ID_FIREWALLAPI: u32 = 131;

/// The line of event 131: `firewallapi_fehlt code=0x0000007E`, an error, at most once per process (the load is tried once). The
/// list of the loopback exceptions is then never read, and every request that needs it fails closed. `code` is the Win32 code
/// of the failed load, or 127 (`ERROR_PROC_NOT_FOUND`) for a missing function.
#[must_use]
pub fn firewallapi_fehlt(code: u32) -> Ereignis {
    Ereignis {
        id: ID_FIREWALLAPI,
        schwere: Schwere::Fehler,
        text: format!("firewallapi_fehlt code=0x{code:08X}"),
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
        self.melden_mit(jetzt, code, op, None)
    }

    /// [`Bremse::melden`] with the source of a `dienst.intern` in the line of the refusal ([`abweisung_mit`]). The brake counts
    /// by code alone: the source changes no count.
    pub fn melden_mit(
        &mut self,
        jetzt: Instant,
        code: Code,
        op: Option<Op>,
        quelle: Option<Quelle>,
    ) -> Vec<Ereignis> {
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
        aus.push(abweisung_mit(code, op, quelle));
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
    fn die_zeile_der_bleibenden_erlaubnis() {
        assert_eq!(
            erlaubnis_bleibt(Anlass::LaufEnde, 2, 0x8007_0005),
            Some(Ereignis {
                id: 130,
                schwere: Schwere::Warnung,
                text: "erlaubnis_bleibt anlass=lauf_ende rest=2 fehler=0x80070005".to_owned()
            })
        );
        // eight hex digits, upper case, with leading zeros
        assert_eq!(
            erlaubnis_bleibt(Anlass::JobLeer, 8, 0x0000_00ab).map(|e| e.text),
            Some("erlaubnis_bleibt anlass=job_leer rest=8 fehler=0x000000AB".to_owned())
        );
        assert_eq!(
            erlaubnis_bleibt(Anlass::JobLeer, 1, u32::MAX).map(|e| e.text),
            Some("erlaubnis_bleibt anlass=job_leer rest=1 fehler=0xFFFFFFFF".to_owned())
        );
        assert_eq!(
            erlaubnis_bleibt(Anlass::LaufEnde, 3, 0).map(|e| e.text),
            Some("erlaubnis_bleibt anlass=lauf_ende rest=3 fehler=0x00000000".to_owned())
        );
        // nothing stands, or more than a run can have: no line
        assert_eq!(erlaubnis_bleibt(Anlass::LaufEnde, 0, 5), None);
        assert_eq!(erlaubnis_bleibt(Anlass::JobLeer, 9, 5), None);
        assert_eq!(ERLAUBNISSE_JE_LAUF, 8);
        // 130 meets no id of a refusal and no other fixed id
        for c in Code::ALLE {
            assert_ne!(id(c), ID_ERLAUBNIS_BLEIBT);
        }
        assert!(![ID_STUFE12, ID_VERGIFTET, ID_UNTERDRUECKT].contains(&ID_ERLAUBNIS_BLEIBT));
    }

    #[test]
    fn die_zeile_der_fehlenden_firewallapi_traegt_nur_den_code() {
        assert_eq!(
            firewallapi_fehlt(126),
            Ereignis {
                id: 131,
                schwere: Schwere::Fehler,
                text: "firewallapi_fehlt code=0x0000007E".to_owned(),
            }
        );
        assert_eq!(
            firewallapi_fehlt(127).text,
            "firewallapi_fehlt code=0x0000007F"
        );
        // 131 meets no id of a refusal and no other fixed id
        for c in Code::ALLE {
            assert_ne!(id(c), ID_FIREWALLAPI);
        }
        assert!(
            ![
                ID_STUFE12,
                ID_VERGIFTET,
                ID_UNTERDRUECKT,
                ID_ERLAUBNIS_BLEIBT
            ]
            .contains(&ID_FIREWALLAPI)
        );
    }

    #[test]
    fn die_bleibende_erlaubnis_nennt_nur_worte_und_zahlen() {
        for anlass in [Anlass::LaufEnde, Anlass::JobLeer] {
            for rest in 1..=ERLAUBNISSE_JE_LAUF {
                for fehler in [0, 5, 0x8007_0005, 0x8032_0001, u32::MAX] {
                    let e = erlaubnis_bleibt(anlass, rest, fehler).expect("line");
                    let z = e.text;
                    // the form of the contract: four fields, each a fixed word or a number
                    let teile: Vec<&str> = z.split(' ').collect();
                    assert_eq!(teile.len(), 4, "{z}");
                    assert_eq!(teile[0], "erlaubnis_bleibt", "{z}");
                    assert_eq!(teile[1], format!("anlass={}", anlass.text()), "{z}");
                    assert_eq!(teile[2], format!("rest={rest}"), "{z}");
                    let hex = teile[3].strip_prefix("fehler=0x").expect("fehler");
                    assert_eq!(hex.len(), 8, "{z}");
                    assert!(
                        hex.bytes()
                            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)),
                        "{z}"
                    );
                    assert_eq!(u32::from_str_radix(hex, 16), Ok(fehler), "{z}");
                    // no SID, no path, no name
                    assert!(
                        !z.to_ascii_lowercase().contains("s-1-")
                            && !z.contains('\\')
                            && !z.contains('/')
                            && !z.contains(':'),
                        "{z}"
                    );
                }
            }
        }
    }

    #[test]
    fn die_bleibende_erlaubnis_kennt_keine_bremse() {
        // more lines than the cap of a code and of all codes: each comes, and the brake of the refusals counts none of them
        let t0 = Instant::now();
        let mut b = Bremse::default();
        for n in 0..=GESAMT {
            assert!(erlaubnis_bleibt(Anlass::LaufEnde, 2, n).is_some(), "{n}");
        }
        for _ in 0..JE_CODE {
            assert_eq!(b.melden(t0, Code::Intern, None).len(), 1);
        }
        assert_eq!(b.melden(t0, Code::Intern, None), NICHTS);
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

    /// Finding W16 (09.12.2026): the line of event 118 names the source of a `dienst.intern`; without one it stays as before.
    #[test]
    fn die_zeile_von_118_nennt_die_quelle() {
        let engine = Quelle::Engine(wfp::Fehler {
            schritt: wfp::Schritt::SperreV4,
            code: 0x8032_0005,
        });
        assert_eq!(
            abweisung_mit(Code::Intern, Some(Op::ProjektNeu), Some(engine)),
            Ereignis {
                id: 118,
                schwere: Schwere::Fehler,
                text: "dienst.intern op=projekt_neu stufe=18 quelle=engine schritt=sperre_v4 code=0x80320005"
                    .to_owned()
            }
        );
        // eight hex digits, upper case, with leading zeros; the step by its word
        let klein = Quelle::Engine(wfp::Fehler {
            schritt: wfp::Schritt::Beginn,
            code: 0xab,
        });
        assert_eq!(
            zeile_mit(Code::Intern, None, Some(klein)),
            "dienst.intern op=- stufe=18 quelle=engine schritt=txn_beginn code=0x000000AB"
        );
        for (q, wort) in [
            (Quelle::ProjektSid, "projekt_sid"),
            (Quelle::Stand, "stand"),
            (Quelle::Helfer, "helfer"),
        ] {
            assert_eq!(
                zeile_mit(Code::Intern, Some(Op::ProjektNeu), Some(q)),
                format!("dienst.intern op=projekt_neu stufe=18 quelle={wort}")
            );
        }
        // without a source: the line of before
        assert_eq!(
            zeile_mit(Code::Intern, Some(Op::Peer), None),
            "dienst.intern op=peer stufe=18"
        );
        // every other code: the line of before, also with a source
        for c in Code::ALLE.into_iter().filter(|c| *c != Code::Intern) {
            assert_eq!(
                abweisung_mit(c, Some(Op::ProjektNeu), Some(Quelle::Helfer)),
                abweisung(c, Some(Op::ProjektNeu))
            );
        }
    }

    /// Every word of a source: only small letters, digits, `_`, `=`, a space and the upper hex digits of the code; no path, SID
    /// or name can stand in it.
    #[test]
    fn die_quelle_nennt_nur_worte_und_zahlen() {
        let schritte = [
            wfp::Schritt::Engine,
            wfp::Schritt::Beginn,
            wfp::Schritt::Provider,
            wfp::Schritt::Sublayer,
            wfp::Schritt::SperreV4,
            wfp::Schritt::SperreV6,
            wfp::Schritt::Erlaubnis,
            wfp::Schritt::Aufzaehlen,
            wfp::Schritt::Rueckgelesen,
            wfp::Schritt::Loeschen,
            wfp::Schritt::Abschluss,
        ];
        let quellen = schritte
            .iter()
            .map(|s| {
                Quelle::Engine(wfp::Fehler {
                    schritt: *s,
                    code: u32::MAX,
                })
            })
            .chain([Quelle::ProjektSid, Quelle::Stand, Quelle::Helfer]);
        for q in quellen {
            let t = q.text();
            assert!(t.starts_with("quelle="), "{t}");
            assert!(
                t.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"ABCDEF_= ".contains(&b)),
                "{t}"
            );
        }
    }

    /// The brake counts by code alone: a source changes no count, and its line carries the source.
    #[test]
    fn die_bremse_traegt_die_quelle_und_zaehlt_nur_den_code() {
        let t0 = Instant::now();
        let mut b = Bremse::default();
        let q = Some(Quelle::ProjektSid);
        for i in 0..JE_CODE {
            let e = if i % 2 == 0 {
                b.melden_mit(t0, Code::Intern, Some(Op::ProjektNeu), q)
            } else {
                b.melden(t0, Code::Intern, Some(Op::ProjektNeu))
            };
            let soll = if i % 2 == 0 {
                "dienst.intern op=projekt_neu stufe=18 quelle=projekt_sid"
            } else {
                "dienst.intern op=projekt_neu stufe=18"
            };
            assert_eq!(texte(&e), [soll]);
        }
        assert_eq!(
            b.melden_mit(t0, Code::Intern, Some(Op::ProjektNeu), q),
            NICHTS
        );
        let e = b.melden_mit(t0 + FENSTER, Code::Intern, Some(Op::ProjektNeu), q);
        assert_eq!(
            texte(&e),
            [
                "dienst.intern unterdrueckt=1 fenster=60s",
                "dienst.intern op=projekt_neu stufe=18 quelle=projekt_sid"
            ]
        );
    }
}

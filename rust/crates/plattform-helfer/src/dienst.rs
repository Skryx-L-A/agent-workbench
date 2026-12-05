//! The admin helper without the system: the name of its service and of its pipe, the access list of the pipe, the course of
//! one connection, the stages 1, 6 and 7, and the one entry on `\\.\MountPointManager` (contract
//! `rust/spec/windows-einschluss/README.md`, section "Admin-Helfer").
//!
//! The order of the checks is the one of the contract. Stage 1 (the caller) decides before every other stage, although the
//! caller can be measured only after the first bytes were read: under Windows `ImpersonateNamedPipeClient` fails before a
//! read with error 1368. So [`bedienen`] reads the line first, measures the caller twice, and answers `ABGELEHNT aufrufer`
//! for anybody but the platform service, whatever the line held. A connection that gets this answer never touches the list.
//!
//! Stage 6 asks the filter engine, stage 7 is every other error, and the list of the loopback exceptions is read whole and
//! written back with exactly one change ([`entscheiden`]). What the system gives is a [`Lage`]; its Windows part stands in
//! `sys::windows`, so the course and every decision are tested on every system.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::zeile::{self, Ablehnung, Ergebnis, Sid, Verb};

// One connection and the caller are those of the service frame (`dienstrahmen`), which implements them under Windows; the
// course of a connection of this service is [`bedienen`].
pub use dienstrahmen::{Aufrufer, Lesen, OhneAufrufer, Verbindung};

/// The name of the service at the service control manager.
pub const NAME: &str = "wb-helfer";

/// The name of the pipe.
pub const PIPE: &str = r"\\.\pipe\wb-helfer";

/// The account of the platform service, whose SID is the only caller the helper serves.
pub const PLATTFORMKONTO: &str = r"NT SERVICE\wb-plattform";

/// The read limit of one line: past it the helper closes the connection without an answer (stage 2 of the contract, the row
/// "kein LF binnen 3 s").
pub const LESEFRIST: Duration = Duration::from_secs(3);

/// The lasting blocks one `AppContainer` SID must have in the sublayer of the platform service before `SETZE` is allowed:
/// one at `ALE_AUTH_CONNECT_V4` and one at `ALE_AUTH_CONNECT_V6` (stage 6; decision of the orchestrator, 04.12.2026, E-5 and
/// E-13). The number alone is not the test, [`Sperren::paar`] is: see [`SPERREN_JE_SCHICHT`].
pub const SPERREN_JE_SID: usize = 2;

/// The lasting blocks one `AppContainer` SID must have **per layer**: exactly one.
///
/// Counting to [`SPERREN_JE_SID`] alone would let two blocks of the same layer pass, and a SID with two V4 blocks and no V6
/// block reaches `[::1]` with a loopback exception and without a block. That is the finding S-1 of the review of 04.12.2026
/// and against the property W5 of the contract.
pub const SPERREN_JE_SCHICHT: usize = 1;

/// The rights of the platform service on the pipe: `FILE_GENERIC_READ | FILE_WRITE_DATA | FILE_WRITE_ATTRIBUTES |
/// FILE_WRITE_EA` (`0x0012019B`), that is read and write without `FILE_APPEND_DATA`, which on a pipe is
/// [`FILE_CREATE_PIPE_INSTANCE`]. With that right the platform service could add an own instance to the pipe of the helper
/// and answer its clients; it has no reason to (the pattern of `steuerpipe::RECHTE_NUTZER`).
pub const RECHTE_DIENST: u32 = 0x0012_019B;

/// `FILE_APPEND_DATA`, on a pipe `FILE_CREATE_PIPE_INSTANCE`: only `SYSTEM` has it, which is the account of the helper
/// itself.
pub const FILE_CREATE_PIPE_INSTANCE: u32 = 0x0000_0004;

/// The security descriptor of the pipe in SDDL: owner and group are the account of the own process (`eigen`, under the
/// service control manager `S-1-5-18`), the access list is protected (nothing inherited) and allows exactly two trustees,
/// `SYSTEM` and the service SID of the platform service (`plattform`). No interactive user, no administrator, no package SID
/// and no capability: neither an agent nor a person can open the pipe, so a caller of another kind meets error 5 before any
/// byte of it is read (cases `helfer-aufrufer-agent`, `helfer-aufrufer-person`).
#[must_use]
pub fn sddl(eigen: &str, plattform: &str) -> String {
    format!("O:{eigen}G:{eigen}D:P(A;;GA;;;SY)(A;;0x{RECHTE_DIENST:x};;;{plattform})")
}

/// Stage 1, the double check of the contract: the token of the impersonated client and the process of the client must both
/// carry the SID of the platform service. A measurement that failed is no caller.
#[must_use]
pub fn aufrufer_ok(token: Option<&str>, prozess: Option<&str>, plattform: &str) -> bool {
    token == Some(plattform) && prozess == Some(plattform)
}

/// The device whose access list the helper mends at the system start.
pub const GERAET: &str = r"\\.\MountPointManager";

/// The name of the one capability of the workbench; its SID gets the entry on [`GERAET`] (contract, addendum "Vorprobe V1",
/// point 1).
pub const FAEHIGKEIT: &str = "werkbankEinschluss";

/// `FILE_GENERIC_READ`, the `FR` of SDDL: the one right the capability gets on [`GERAET`] (contract, addendum "Vorprobe V1",
/// point 7). Measured on 30.11.2026: with it the final path of a folder and `realpathSync.native` work in the container, and
/// a writing IOCTL still fails with error 5.
pub const FR: u32 = 0x0012_0089;

/// One entry of an access list, as much of it as the decision needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eintrag {
    /// The trustee, written as a SID.
    pub sid: String,
    /// The access mask.
    pub maske: u32,
    /// Whether the entry allows (an `A` of SDDL) or denies.
    pub erlaubt: bool,
}

/// Whether [`GERAET`] still needs its entry: `true` when no allowing entry of `faehigkeit` carries every bit of [`FR`].
///
/// The entry holds only until the next start of the system, so the helper looks every time it starts; it writes only when the
/// entry is missing, so a list that somebody widened on purpose stays as it is.
#[must_use]
pub fn eintrag_fehlt(liste: &[Eintrag], faehigkeit: &str) -> bool {
    !liste
        .iter()
        .any(|e| e.erlaubt && e.sid == faehigkeit && e.maske & FR == FR)
}

/// The answer to one connection, in the order of the table of the contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Antwort {
    /// Stage 1: the caller is not the platform service.
    Aufrufer,
    /// The stages 2 to 5 of the line ([`crate::zeile`]).
    Zeile(Ablehnung),
    /// Stage 6: `SETZE` for a SID that does not hold exactly one lasting block per layer in the sublayer of the platform
    /// service ([`Sperren::paar`]).
    OhneSperre,
    /// Stage 7: every other error.
    Intern,
    /// `SETZE` done; `vorher` says whether the SID stood in the list already.
    Gesetzt {
        /// Whether the SID stood in the list before.
        vorher: bool,
    },
    /// `ENTFERNE` done; `vorher` says whether the SID stood in the list.
    Entfernt {
        /// Whether the SID stood in the list before.
        vorher: bool,
    },
}

impl Antwort {
    /// The stage of a refusal; `None` for a success.
    #[must_use]
    pub fn stufe(&self) -> Option<u8> {
        match self {
            Antwort::Aufrufer => Some(1),
            Antwort::Zeile(a) => Some(a.stufe()),
            Antwort::OhneSperre => Some(6),
            Antwort::Intern => Some(7),
            Antwort::Gesetzt { .. } | Antwort::Entfernt { .. } => None,
        }
    }

    /// The answer line with its LF.
    #[must_use]
    pub fn zeile(&self) -> Vec<u8> {
        let zahl = |vorher: bool| u8::from(vorher);
        match self {
            Antwort::Aufrufer => b"ABGELEHNT aufrufer\n".to_vec(),
            Antwort::Zeile(a) => a.antwort().to_vec(),
            Antwort::OhneSperre => b"ABGELEHNT ohne_sperre\n".to_vec(),
            Antwort::Intern => b"ABGELEHNT intern\n".to_vec(),
            Antwort::Gesetzt { vorher } => {
                format!("OK gesetzt vorher={}\n", zahl(*vorher)).into_bytes()
            }
            Antwort::Entfernt { vorher } => {
                format!("OK entfernt vorher={}\n", zahl(*vorher)).into_bytes()
            }
        }
    }
}

/// One entry of the list of the loopback exceptions: the SID as text, and the attribute the system holds beside it.
///
/// The documentation of `NetworkIsolationSetAppContainerConfig` describes no attribute and its own example sets none, so
/// every entry this product writes itself has `merkmale: 0`. An entry that was already there keeps the value it had: the
/// contract says "every other SID stays", and that is the whole entry, not only its SID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ausnahme {
    /// The `AppContainer` SID of the entry, as text.
    pub sid: String,
    /// The field `Attributes` of the `SID_AND_ATTRIBUTES` of the entry.
    pub merkmale: u32,
}

impl Ausnahme {
    /// A new entry of this product: the SID, without an attribute.
    #[must_use]
    pub fn neu(sid: &str) -> Self {
        Self {
            sid: sid.to_owned(),
            merkmale: 0,
        }
    }
}

/// The one change of the list, and the answer it earns: the whole list as it must be written back, or `None` when it is
/// already as it should be.
///
/// Every other entry keeps its place and its attribute; a `SETZE` appends at the end. A list that already holds the SID (or
/// already lacks it) is not written at all, and the answer says `vorher=1` (or `vorher=0`), so a repeated request changes
/// nothing (the case `helfer-setze-wiederholt`).
#[must_use]
pub fn entscheiden(verb: Verb, sid: &Sid, liste: &[Ausnahme]) -> (Antwort, Option<Vec<Ausnahme>>) {
    let vorher = liste.iter().any(|e| e.sid == sid.as_str());
    match verb {
        Verb::Setze => {
            let neu = (!vorher).then(|| {
                let mut neu = liste.to_vec();
                neu.push(Ausnahme::neu(sid.as_str()));
                neu
            });
            (Antwort::Gesetzt { vorher }, neu)
        }
        Verb::Entferne => {
            let neu = vorher.then(|| {
                liste
                    .iter()
                    .filter(|e| e.sid != sid.as_str())
                    .cloned()
                    .collect()
            });
            (Antwort::Entfernt { vorher }, neu)
        }
    }
}

/// The lasting blocks of one SID in the sublayer of the platform service, counted per layer.
///
/// Stage 6 asks for the pair of the contract and not for a number: two blocks of the same layer are not the pair, and a SID
/// with only the V4 block would otherwise reach the loopback of `[::1]` without a block, against the property W5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sperren {
    /// The lasting blocks at `FWPM_LAYER_ALE_AUTH_CONNECT_V4`.
    pub v4: usize,
    /// The lasting blocks at `FWPM_LAYER_ALE_AUTH_CONNECT_V6`.
    pub v6: usize,
}

impl Sperren {
    /// Whether the SID holds exactly the pair of the contract: one lasting block per layer.
    #[must_use]
    pub fn paar(&self) -> bool {
        self.v4 == SPERREN_JE_SCHICHT && self.v6 == SPERREN_JE_SCHICHT
    }
}

/// What the system gives for one request: the lasting blocks of a SID, the list of the loopback exceptions, and its write.
pub trait Lage {
    /// The lasting blocks of `sid` in the sublayer of the platform service, per layer; `None` is stage 7.
    fn sperren(&self, sid: &Sid) -> Option<Sperren>;
    /// The whole list of the loopback exceptions (`NetworkIsolationGetAppContainerConfig`); `None` is stage 7.
    fn liste(&self) -> Option<Vec<Ausnahme>>;
    /// Writes `liste` back (`NetworkIsolationSetAppContainerConfig`); `false` is stage 7.
    fn schreiben(&self, liste: &[Ausnahme]) -> bool;
}

/// The answer to a well-formed request: stage 6, then the list, then stage 7.
///
/// `SETZE` asks the engine first, so a SID without its blocks is refused before the list is even read. `ENTFERNE` never asks:
/// a SID must leave the list also when its blocks are gone already, or a loopback exception could outlive its block, which the
/// property W5 of the contract forbids.
#[must_use]
pub fn antworten<L: Lage + ?Sized>(verb: Verb, sid: &Sid, lage: &L) -> Antwort {
    if verb == Verb::Setze {
        match lage.sperren(sid) {
            None => return Antwort::Intern,
            Some(s) if !s.paar() => return Antwort::OhneSperre,
            Some(_) => {}
        }
    }
    let Some(liste) = lage.liste() else {
        return Antwort::Intern;
    };
    let (antwort, neu) = entscheiden(verb, sid, &liste);
    match neu {
        Some(neu) if !lage.schreiben(&neu) => Antwort::Intern,
        _ => antwort,
    }
}

/// One connection as the helper sees it: a connection of the frame, and the caller measured twice.
pub trait Helferverbindung: Verbindung {
    /// The user SID from the impersonation of the client (`ImpersonateNamedPipeClient`); `None` when it cannot be measured.
    fn token_sid(&mut self) -> Option<String>;
    /// The user SID of the token of the process of the client (`GetNamedPipeClientProcessId`, then its token); `None` when it
    /// cannot be measured.
    ///
    /// This second measurement is an addition, not the ground of stage 1. The first one is the impersonated token of the
    /// client and carries no race; a process id can be reused, but [`aufrufer_ok`] needs **both** measurements to name the
    /// platform service, so a reused id can only make the check refuse, never accept. A failed measurement gives `None`,
    /// which [`aufrufer_ok`] refuses as well (fail closed). Finding H-1 of the review of 04.12.2026.
    fn prozess_sid(&mut self) -> Option<String>;
}

/// How a connection ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ausgang {
    /// One answer was written (or writing failed, `geschrieben` `false`).
    Beantwortet {
        /// The answer.
        antwort: Antwort,
        /// Whether writing succeeded.
        geschrieben: bool,
    },
    /// No line within [`LESEFRIST`]: closed without an answer.
    Frist,
    /// The client closed before the LF, or a read failed: closed without an answer.
    Abbruch,
}

/// The bytes one read takes at a time; a request is at most [`zeile::GRENZE`] bytes.
const PUFFER: usize = 1024;

/// Serves one connection: reads one line within [`LESEFRIST`], measures the caller twice, then answers once.
///
/// Without a byte, or without a LF before the end of the connection or the deadline, there is no answer, and the list stays
/// untouched. Every refusal leaves the list as it is; only a success writes it back, and then with exactly one change.
pub fn bedienen<V: Helferverbindung + ?Sized, L: Lage + ?Sized>(
    v: &mut V,
    lage: &L,
    plattform: &str,
    beginn: Instant,
) -> Ausgang {
    let bis = beginn + LESEFRIST;
    let mut roh: Vec<u8> = Vec::new();
    let mut puffer = [0_u8; PUFFER];
    let gelesen = loop {
        match v.lesen(&mut puffer, bis) {
            Lesen::Stueck(n) => {
                roh.extend_from_slice(&puffer[..n.min(PUFFER)]);
                match zeile::pruefen(&roh) {
                    Ergebnis::KeineAntwort => {}
                    Ergebnis::Abgelehnt(a) => break Err(a),
                    Ergebnis::Anfrage(verb, sid) => break Ok((verb, sid)),
                }
            }
            Lesen::Frist => return Ausgang::Frist,
            Lesen::Ende | Lesen::Fehler => return Ausgang::Abbruch,
        }
    };
    // stage 1 before every other stage, measured after the read (error 1368 before it)
    let token = v.token_sid();
    let prozess = v.prozess_sid();
    let antwort = if aufrufer_ok(token.as_deref(), prozess.as_deref(), plattform) {
        match gelesen {
            Err(a) => Antwort::Zeile(a),
            Ok((verb, sid)) => antworten(verb, &sid, lage),
        }
    } else {
        Antwort::Aufrufer
    };
    let geschrieben = v.schreiben(&antwort.zeile());
    Ausgang::Beantwortet {
        antwort,
        geschrieben,
    }
}

/// Serves one connection, and only one at a time: takes `sperre` for the whole of reading, changing and writing, and gives
/// it back when the connection is answered.
///
/// `NetworkIsolationSetAppContainerConfig` writes the whole list, so two requests at once would overwrite each other, and a
/// lost `ENTFERNE` would leave an exception whose blocks the service deletes right after — an exception without a block,
/// against the property W5 (finding S-2 of the review of 04.12.2026). The frame gives every connection its own thread, so
/// the helper may not rely on the caller holding one connection at a time. The lock costs nothing: there is one request per
/// project change.
///
/// A poisoned lock means a thread panicked inside a request; then this connection gets stage 7 and nothing is read or
/// written. Never an answer that allows something.
///
/// The read limit starts when the lock is taken, not when the connection was accepted: a connection that waits for the lock
/// does not lose its three seconds.
pub fn bedienen_einzeln<V: Helferverbindung + ?Sized, L: Lage + ?Sized>(
    v: &mut V,
    lage: &L,
    plattform: &str,
    sperre: &Mutex<()>,
) -> Ausgang {
    let Ok(_eine) = sperre.lock() else {
        let antwort = Antwort::Intern;
        let geschrieben = v.schreiben(&antwort.zeile());
        return Ausgang::Beantwortet {
            antwort,
            geschrieben,
        };
    };
    bedienen(v, lage, plattform, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-15-2-1-2-3-4-5-6-7";

    fn sid(s: &str) -> Sid {
        Sid::aus_text(s).expect("Form")
    }

    /// Every answer of the table of the contract, with its stage and its line.
    #[test]
    fn jede_antwort_mit_stufe_und_zeile() {
        let alle = [
            (Antwort::Aufrufer, Some(1), "ABGELEHNT aufrufer"),
            (
                Antwort::Zeile(Ablehnung::ZuLang),
                Some(2),
                "ABGELEHNT zu_lang",
            ),
            (
                Antwort::Zeile(Ablehnung::AnfrageForm),
                Some(3),
                "ABGELEHNT anfrage_form",
            ),
            (
                Antwort::Zeile(Ablehnung::AnfrageUnbekannt),
                Some(4),
                "ABGELEHNT anfrage_unbekannt",
            ),
            (
                Antwort::Zeile(Ablehnung::SidForm),
                Some(5),
                "ABGELEHNT sid_form",
            ),
            (Antwort::OhneSperre, Some(6), "ABGELEHNT ohne_sperre"),
            (Antwort::Intern, Some(7), "ABGELEHNT intern"),
            (
                Antwort::Gesetzt { vorher: false },
                None,
                "OK gesetzt vorher=0",
            ),
            (
                Antwort::Gesetzt { vorher: true },
                None,
                "OK gesetzt vorher=1",
            ),
            (
                Antwort::Entfernt { vorher: false },
                None,
                "OK entfernt vorher=0",
            ),
            (
                Antwort::Entfernt { vorher: true },
                None,
                "OK entfernt vorher=1",
            ),
        ];
        for (antwort, stufe, zeile) in &alle {
            assert_eq!(antwort.stufe(), *stufe, "{antwort:?}");
            assert_eq!(antwort.zeile(), format!("{zeile}\n").into_bytes());
        }
        // every line ends with exactly one LF and holds no other one
        for (antwort, ..) in &alle {
            let z = antwort.zeile();
            // exactly one LF, and it is the last byte
            assert_eq!(
                z.iter().position(|b| *b == b'\n'),
                Some(z.len() - 1),
                "{antwort:?}"
            );
        }
        // the eleven lines differ
        let mut zeilen: Vec<Vec<u8>> = alle.iter().map(|(a, ..)| a.zeile()).collect();
        zeilen.sort();
        zeilen.dedup();
        assert_eq!(zeilen.len(), alle.len());
    }

    /// `SETZE` appends, `ENTFERNE` takes out, and a list that is already right is not written. The attribute of every other
    /// entry comes back unchanged, and a new entry has none (finding H-3 of the review).
    #[test]
    fn eine_aenderung_an_der_liste() {
        let s = sid(SID);
        // the attribute 7 is no value this product writes; it stands here to be kept
        let fremd = Ausnahme {
            sid: "S-1-15-2-9-9-9-9-9-9-9".to_owned(),
            merkmale: 7,
        };
        let andere = [fremd.clone()];
        assert_eq!(
            entscheiden(Verb::Setze, &s, &andere),
            (
                Antwort::Gesetzt { vorher: false },
                Some(vec![fremd.clone(), Ausnahme::neu(SID)])
            )
        );
        assert_eq!(
            entscheiden(Verb::Entferne, &s, &andere),
            (Antwort::Entfernt { vorher: false }, None)
        );
        let mit = vec![fremd.clone(), Ausnahme::neu(SID)];
        assert_eq!(
            entscheiden(Verb::Setze, &s, &mit),
            (Antwort::Gesetzt { vorher: true }, None)
        );
        assert_eq!(
            entscheiden(Verb::Entferne, &s, &mit),
            (Antwort::Entfernt { vorher: true }, Some(andere.to_vec()))
        );
        // a list that holds the SID twice loses both entries
        let doppelt = vec![Ausnahme::neu(SID), fremd.clone(), Ausnahme::neu(SID)];
        assert_eq!(
            entscheiden(Verb::Entferne, &s, &doppelt),
            (Antwort::Entfernt { vorher: true }, Some(andere.to_vec()))
        );
        // an entry of this product carries no attribute
        assert_eq!(Ausnahme::neu(SID).merkmale, 0);
    }

    /// Stage 6 asks for one block per layer, not for a number of two.
    #[test]
    fn die_sperren_je_schicht() {
        assert!(Sperren { v4: 1, v6: 1 }.paar());
        for s in [
            Sperren { v4: 2, v6: 0 },
            Sperren { v4: 0, v6: 2 },
            Sperren { v4: 1, v6: 0 },
            Sperren { v4: 0, v6: 1 },
            Sperren { v4: 2, v6: 1 },
            Sperren { v4: 1, v6: 2 },
            Sperren::default(),
        ] {
            assert!(!s.paar(), "{s:?}");
        }
        // two blocks of the same layer reach the number of the contract and are still not the pair
        let zwei = Sperren { v4: 2, v6: 0 };
        assert_eq!(zwei.v4 + zwei.v6, SPERREN_JE_SID);
        assert!(!Sperren { v4: 2, v6: 0 }.paar());
        assert_eq!(SPERREN_JE_SCHICHT, 1);
    }

    /// The name of the account whose SID the helper serves.
    #[test]
    fn das_konto_des_plattformdienstes() {
        assert_eq!(PLATTFORMKONTO, r"NT SERVICE\wb-plattform");
        assert_eq!(NAME, "wb-helfer");
        assert!(PIPE.ends_with(NAME));
    }
}

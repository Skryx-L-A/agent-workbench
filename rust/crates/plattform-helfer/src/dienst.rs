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

use crate::schluessel::{self, Guid};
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

/// `FWP_SID` of `FWP_DATA_TYPE`: the type of the value of the condition `ALE_PACKAGE_ID`. Taken from the SDK, not measured;
/// a wrong value would count no block at all, so `SETZE` would answer `ohne_sperre` (fail closed) and the VM block sees it.
pub const FWP_SID: u32 = 13;
/// `FWP_UINT32` of `FWP_DATA_TYPE`: the type of the value of the condition `FLAGS`, a number in the union itself. Taken from
/// the SDK (3 in `windows-sys` 0.61.2), not measured; a wrong value counts no block (fail closed).
pub const FWP_UINT32: u32 = 3;
/// `FWP_MATCH_EQUAL` of `FWP_MATCH_TYPE`: the comparison of the package condition of a block.
pub const VERGLEICH_GLEICH: u32 = 0;
/// `FWP_MATCH_FLAGS_ALL_SET` of `FWP_MATCH_TYPE` (6 in `windows-sys` 0.61.2): the comparison of the flag condition of a block.
pub const VERGLEICH_FLAGGEN_ALLE: u32 = 6;
/// `FWP_CONDITION_FLAG_IS_LOOPBACK`: the value of the flag condition of a block (contract `windows-einschluss`, addendum N1,
/// point 3, since 10.12.2026). It covers `127.0.0.0/8`, `::1` and every own address of the computer.
pub const FLAG_IST_LOOPBACK: u32 = 0x0000_0001;

/// One condition of a filter as stage 6 reads it from the engine: its field, its comparison, the type of its value and the
/// value. The Windows part only copies the structure of the engine into it; [`ist_sperre`] decides on every system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bedingung {
    /// The field (`fieldKey`).
    pub feld: Guid,
    /// The comparison (`matchType`).
    pub vergleich: u32,
    /// The type of the value (`conditionValue.type`).
    pub art: u32,
    /// The value.
    pub wert: Bedingungswert,
}

/// The value of a [`Bedingung`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bedingungswert {
    /// The SID of a value of the type [`FWP_SID`] as text; `None` when the pointer was null or the SID could not be read.
    Sid(Option<String>),
    /// The union of every other type as it stands, eight bytes. A number of the type [`FWP_UINT32`] lies in its low four bytes
    /// (every Windows target of this workspace is little-endian).
    Roh(u64),
}

/// Whether the conditions of a filter are exactly the conditions of a lasting block of `sid`: two, the package condition
/// (`ALE_PACKAGE_ID`, `FWP_MATCH_EQUAL`, `FWP_SID` on `sid`) and the flag condition (`FLAGS`, `FWP_MATCH_FLAGS_ALL_SET`,
/// `FWP_UINT32` on exactly `FWP_CONDITION_FLAG_IS_LOOPBACK`), in either order.
///
/// A further condition, a second package condition or a second flag condition makes it no block: each would narrow the block
/// or show a filter the platform service did not lay, so stage 6 does not count it (fail closed; decision of 10.12.2026,
/// contract `windows-einschluss`, stage 6). The platform service reads a block with the same strictness
/// (`plattform::wfp::form_von`) and replaces any other own filter before it sends `SETZE`.
#[must_use]
pub fn ist_sperre(bedingungen: &[Bedingung], sid: &Sid) -> bool {
    let [a, b] = bedingungen else {
        return false;
    };
    (paketbedingung(a, sid) && loopback_flagge(b)) || (loopback_flagge(a) && paketbedingung(b, sid))
}

/// Whether `b` is the package condition of a block of `sid`.
fn paketbedingung(b: &Bedingung, sid: &Sid) -> bool {
    b.feld == schluessel::ALE_PACKAGE_ID
        && b.vergleich == VERGLEICH_GLEICH
        && b.art == FWP_SID
        && matches!(&b.wert, Bedingungswert::Sid(Some(t)) if t == sid.as_str())
}

/// Whether `b` is the loopback flag of a block: `FWP_MATCH_FLAGS_ALL_SET` on exactly `FWP_CONDITION_FLAG_IS_LOOPBACK`, of the
/// type `FWP_UINT32`; another flag beside it would narrow the block, so it counts not.
fn loopback_flagge(b: &Bedingung) -> bool {
    b.feld == schluessel::FLAGS
        && b.vergleich == VERGLEICH_FLAGGEN_ALLE
        && b.art == FWP_UINT32
        && matches!(b.wert, Bedingungswert::Roh(n) if n & 0xffff_ffff == u64::from(FLAG_IST_LOOPBACK))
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

    fn paket(s: &str) -> Bedingung {
        Bedingung {
            feld: schluessel::ALE_PACKAGE_ID,
            vergleich: VERGLEICH_GLEICH,
            art: FWP_SID,
            wert: Bedingungswert::Sid(Some(s.to_owned())),
        }
    }

    fn flagge() -> Bedingung {
        Bedingung {
            feld: schluessel::FLAGS,
            vergleich: VERGLEICH_FLAGGEN_ALLE,
            art: FWP_UINT32,
            wert: Bedingungswert::Roh(u64::from(FLAG_IST_LOOPBACK)),
        }
    }

    /// The check of stage 6 up to this change: a package condition on the SID and a loopback flag anywhere in the list,
    /// whatever else stood beside them. Only the counter-checks below use it.
    fn alte_pruefung(bedingungen: &[Bedingung], s: &Sid) -> bool {
        bedingungen.iter().any(|b| paketbedingung(b, s)) && bedingungen.iter().any(loopback_flagge)
    }

    /// Exactly the form of a block counts, in either order; a further condition, a doubled condition, or a missing one does
    /// not. Counter-check: the check up to this change counted the three lists with a further or a doubled condition.
    #[test]
    fn nur_die_genaue_form_ist_eine_sperre() {
        let s = sid(SID);
        assert!(ist_sperre(&[paket(SID), flagge()], &s));
        assert!(ist_sperre(&[flagge(), paket(SID)], &s));
        let weitere = Bedingung {
            feld: schluessel::IP_REMOTE_ADDRESS,
            vergleich: VERGLEICH_GLEICH,
            art: 0x100,
            wert: Bedingungswert::Roh(0),
        };
        let zu_viel = [
            ("weitere", vec![paket(SID), flagge(), weitere]),
            ("flagge_doppelt", vec![paket(SID), flagge(), flagge()]),
            ("paket_doppelt", vec![paket(SID), paket(SID), flagge()]),
        ];
        for (name, liste) in &zu_viel {
            assert!(!ist_sperre(liste, &s), "{name}");
            assert!(alte_pruefung(liste, &s), "{name}: the old check counted it");
        }
        let zu_wenig = [
            ("ohne_flagge", vec![paket(SID)]),
            ("ohne_paket", vec![flagge()]),
            ("leer", vec![]),
            ("zwei_pakete", vec![paket(SID), paket(SID)]),
            ("zwei_flaggen", vec![flagge(), flagge()]),
        ];
        for (name, liste) in &zu_wenig {
            assert!(!ist_sperre(liste, &s), "{name}");
            assert!(!alte_pruefung(liste, &s), "{name}");
        }
        // the counter-check of the counter-check: the old check agrees on the exact form
        assert!(alte_pruefung(&[paket(SID), flagge()], &s));
    }

    /// Every mark of the package condition on its own: a wrong one makes the list no block. Counter-check: the right one is.
    #[test]
    fn jedes_merkmal_der_paketbedingung() {
        let s = sid(SID);
        let falsches_paket = [
            ("andere_sid", paket("S-1-15-2-9-9-9-9-9-9-9")),
            (
                "sid_unlesbar",
                Bedingung {
                    wert: Bedingungswert::Sid(None),
                    ..paket(SID)
                },
            ),
            (
                "feld",
                Bedingung {
                    feld: schluessel::FLAGS,
                    ..paket(SID)
                },
            ),
            (
                "vergleich",
                Bedingung {
                    vergleich: VERGLEICH_FLAGGEN_ALLE,
                    ..paket(SID)
                },
            ),
            (
                "art",
                Bedingung {
                    art: FWP_UINT32,
                    ..paket(SID)
                },
            ),
            (
                "roher_wert",
                Bedingung {
                    wert: Bedingungswert::Roh(1),
                    ..paket(SID)
                },
            ),
        ];
        for (name, b) in falsches_paket {
            assert!(!ist_sperre(&[b, flagge()], &s), "paket {name}");
        }
        assert!(ist_sperre(&[paket(SID), flagge()], &s));
    }

    /// Every mark of the flag condition on its own, as `jedes_merkmal_der_paketbedingung`. Counter-check: the high bytes of
    /// the union lie outside a `FWP_UINT32` and change nothing.
    #[test]
    fn jedes_merkmal_der_flagge() {
        let s = sid(SID);
        let falsche_flagge = [
            (
                "feld",
                Bedingung {
                    feld: schluessel::ALE_PACKAGE_ID,
                    ..flagge()
                },
            ),
            (
                "vergleich",
                Bedingung {
                    vergleich: VERGLEICH_GLEICH,
                    ..flagge()
                },
            ),
            (
                "art",
                Bedingung {
                    art: FWP_SID,
                    ..flagge()
                },
            ),
            (
                "weiteres_flag",
                Bedingung {
                    wert: Bedingungswert::Roh(0x3),
                    ..flagge()
                },
            ),
            (
                "kein_flag",
                Bedingung {
                    wert: Bedingungswert::Roh(0),
                    ..flagge()
                },
            ),
            (
                "sid_wert",
                Bedingung {
                    wert: Bedingungswert::Sid(Some(SID.to_owned())),
                    ..flagge()
                },
            ),
        ];
        for (name, b) in falsche_flagge {
            assert!(!ist_sperre(&[paket(SID), b], &s), "flagge {name}");
        }
        let hoch = Bedingung {
            wert: Bedingungswert::Roh(0xdead_beef_0000_0001),
            ..flagge()
        };
        assert!(ist_sperre(&[paket(SID), hoch], &s));
        assert_eq!(
            (
                FWP_SID,
                FWP_UINT32,
                VERGLEICH_GLEICH,
                VERGLEICH_FLAGGEN_ALLE,
                FLAG_IST_LOOPBACK
            ),
            (13, 3, 0, 6, 1)
        );
    }

    /// The name of the account whose SID the helper serves.
    #[test]
    fn das_konto_des_plattformdienstes() {
        assert_eq!(PLATTFORMKONTO, r"NT SERVICE\wb-plattform");
        assert_eq!(NAME, "wb-helfer");
        assert!(PIPE.ends_with(NAME));
    }
}

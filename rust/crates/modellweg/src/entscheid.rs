//! The decision of the model path for one connection under macOS (contract macos-einschluss, version 2, section 4.3; contract
//! 8, section 17b): from the measured values of a connection (peer, mark, certificate) it forms exactly one result, accepted
//! or the code of the refusal. This is a pure function, built and tested on every system. Measuring the values (libproc,
//! `p_uniqueid`, `sandbox_check`, the clock) is the job of the channel of the peer, not of this module.
//!
//! The order is fixed by the contract and checked against the cases `entscheid-*` of version 2:
//!
//! 1. The assignment over libproc gives exactly one PID of the own uid, else `mw.peer_fehler`.
//! 2. `p_uniqueid` is the same before and after the question about the mark, else `mw.peer_fehler`.
//! 3. `sandbox_check` answers 0 or 1 for `kennung` and for `gegen`; any other value is `mw.peer_fehler`.
//! 4. The mark of this run: `kennung` allowed (0) and `gegen` denied (1), else `mw.peer_fremde_sitzung`.
//!    (4a) Steps 1 to 4 took at most [`FRIST`], else `mw.peer_fehler`.
//! 5. The heads carry exactly the certificate of this run (the rule of [`Schein::angenommen`], compared in constant time),
//!    else `mw.schein_falsch`.
//!
//! The certificate is read only through [`Schein`]: its form and the rule of the heads stay in [`crate::schein`]. The time
//! limit is checked after the mark, as the reference of the cases does: a foreign process that is also slow is named as
//! foreign. `mw.peer_frist` does not occur under macOS (no platform service is asked).

use std::time::Duration;

use crate::codes::Code;
use crate::schein::Schein;

/// The longest time the steps 1 to 4 may take together (section 4.3, step 4a). Exactly this duration is still in time.
pub const FRIST: Duration = Duration::from_millis(500);

/// The answer of `sandbox_check` when the operation is allowed.
const ERLAUBT: i32 = 0;
/// The answer of `sandbox_check` when the operation is denied.
const VERBOTEN: i32 = 1;

/// The measured values of one connection, as the channel of the peer delivers them before the first byte is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zuordnung {
    /// The number of processes of the own uid that hold the other end of the connection (libproc). Over a Unix socket with
    /// the audit token the channel gives 1.
    pub treffer: usize,
    /// Whether `p_uniqueid` of the one process was the same before and after the question about the mark, and the
    /// connection still belonged to the same PID afterwards. Over a Unix socket with the audit token the channel gives `true`.
    pub uniqueid_gleich: bool,
    /// The answer of `sandbox_check` for `file-write-data` on the file `kennung` of this run.
    pub kennung: i32,
    /// The answer of `sandbox_check` for `file-write-data` on the file `gegen` of this run.
    pub gegen: i32,
    /// The time the steps 1 to 4 took.
    pub dauer: Duration,
}

/// Whether `antwort` is an answer of `sandbox_check` with a meaning (allowed or denied).
fn klar(antwort: i32) -> bool {
    antwort == ERLAUBT || antwort == VERBOTEN
}

/// The decision for one connection with the measured values `z`, the certificate `schein` of this run and the heads `koepfe`
/// (name and value) of the request: `Ok(())` when the request is accepted, else the code of the refusal. Every refusal closes
/// the connection without a byte to the harness and leaves one line `abgelehnt` with status 403 (contract 8, section 17a.5).
///
/// # Errors
///
/// [`Code::PeerFehler`] for steps 1 to 3 and 4a, [`Code::PeerFremdeSitzung`] for step 4, [`Code::ScheinFalsch`] for step 5.
pub fn entscheiden<'a>(
    z: &Zuordnung,
    schein: &Schein,
    koepfe: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<(), Code> {
    if z.treffer != 1 || !z.uniqueid_gleich || !klar(z.kennung) || !klar(z.gegen) {
        return Err(Code::PeerFehler);
    }
    if z.kennung != ERLAUBT || z.gegen != VERBOTEN {
        return Err(Code::PeerFremdeSitzung);
    }
    if z.dauer > FRIST {
        return Err(Code::PeerFehler);
    }
    if !schein.angenommen(koepfe) {
        return Err(Code::ScheinFalsch);
    }
    Ok(())
}

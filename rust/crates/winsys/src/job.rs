//! The checks of the job of a helper process ("Such-Pipe", section "Lebensdauer"), without the system.

use crate::Fehler;

/// `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: every process of the job ends when the last handle of the job closes.
pub(crate) const BEENDEN_BEIM_SCHLIESSEN: u32 = 0x2000;

/// Whether the limits read back from the job are exactly the one limit this crate sets: `KILL_ON_JOB_CLOSE`, and above all neither
/// `JOB_OBJECT_LIMIT_BREAKAWAY_OK` (0x800) nor `JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK` (0x1000), so that no process of the job can
/// leave it.
pub(crate) fn grenzen_gut(flags: u32) -> bool {
    flags == BEENDEN_BEIM_SCHLIESSEN
}

/// The one thread of a process that was just made suspended, from the ids of the threads of that process in a snapshot.
///
/// # Errors
/// [`Fehler::Job`] unless there is exactly one.
pub(crate) fn ein_faden(ids: &[u32]) -> Result<u32, Fehler> {
    match ids {
        [id] => Ok(*id),
        _ => Err(Fehler::Job),
    }
}

/// Whether `ResumeThread` let the thread go on: it returns the suspend count before the call, which is exactly 1 for the thread
/// of a process made with `CREATE_SUSPENDED` (0 means it ran already, more means it is still suspended, `u32::MAX` an error).
pub(crate) fn fortgesetzt(vorher: u32) -> bool {
    vorher == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the one limit passes; a way out of the job fails.
    #[test]
    fn nur_beenden_beim_schliessen() {
        assert!(grenzen_gut(0x2000));
        for f in [
            0,
            0x800,
            0x1000,
            0x2000 | 0x800,
            0x2000 | 0x1000,
            0x2000 | 0x8,
            0x2002,
        ] {
            assert!(!grenzen_gut(f), "{f:#x}");
        }
    }

    /// Exactly one thread.
    #[test]
    fn genau_ein_faden() {
        assert_eq!(ein_faden(&[42]), Ok(42));
        assert_eq!(ein_faden(&[]), Err(Fehler::Job));
        assert_eq!(ein_faden(&[1, 2]), Err(Fehler::Job));
    }

    /// The suspend count before the call is 1, nothing else.
    #[test]
    fn genau_einmal_fortgesetzt() {
        assert!(fortgesetzt(1));
        for v in [0, 2, u32::MAX] {
            assert!(!fortgesetzt(v), "{v}");
        }
    }
}

//! The wait on a process object (`prozess_signalisiert`): the limit in milliseconds and the reading of the answer of
//! `WaitForSingleObject`, as pure functions that compile and run on every system.

use std::time::Duration;

/// `WAIT_OBJECT_0`: the object is signaled.
const SIGNALISIERT: u32 = 0;
/// `WAIT_TIMEOUT`: the limit passed and the object is not signaled.
const FRIST_ABGELAUFEN: u32 = 0x102;

/// The limit of a wait in milliseconds: never `INFINITE` (`u32::MAX`), so a longer limit is cut to `u32::MAX - 1` and the wait
/// always ends. A limit of zero stays zero: the object is asked without waiting.
pub(crate) fn millisekunden(frist: Duration) -> u32 {
    u32::try_from(frist.as_millis())
        .unwrap_or(u32::MAX)
        .min(u32::MAX - 1)
}

/// The answer of the wait: `Some(true)` for `WAIT_OBJECT_0`, `Some(false)` for `WAIT_TIMEOUT`, `None` for every other value
/// (`WAIT_FAILED`, `WAIT_ABANDONED`, a value the system does not name): the caller counts it as not signaled.
pub(crate) fn urteil(antwort: u32) -> Option<bool> {
    match antwort {
        SIGNALISIERT => Some(true),
        FRIST_ABGELAUFEN => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The limit is cut below `INFINITE` without an overflow; zero stays zero; a limit that fits stays as it is.
    #[test]
    fn frist_in_millisekunden() {
        assert_eq!(millisekunden(Duration::ZERO), 0);
        assert_eq!(millisekunden(Duration::from_millis(1)), 1);
        assert_eq!(millisekunden(Duration::from_secs(5)), 5000);
        assert_eq!(
            millisekunden(Duration::from_millis(u64::from(u32::MAX - 1))),
            u32::MAX - 1
        );
        assert_eq!(
            millisekunden(Duration::from_millis(u64::from(u32::MAX))),
            u32::MAX - 1,
            "exactly INFINITE is cut"
        );
        assert_eq!(
            millisekunden(Duration::from_millis(u64::from(u32::MAX) + 1)),
            u32::MAX - 1
        );
        assert_eq!(millisekunden(Duration::MAX), u32::MAX - 1, "no overflow");
    }

    /// Only `WAIT_OBJECT_0` (0) is "signaled" and only `WAIT_TIMEOUT` (258) is "not yet"; `WAIT_ABANDONED` (128), `WAIT_FAILED`
    /// (`u32::MAX`) and any other value give no answer.
    #[test]
    fn antwort_des_wartens() {
        assert_eq!(urteil(0), Some(true));
        assert_eq!(urteil(258), Some(false));
        assert_eq!(urteil(128), None);
        assert_eq!(urteil(u32::MAX), None);
        assert_eq!(urteil(1), None);
        assert_eq!(urteil(257), None);
        assert_eq!(urteil(259), None);
    }
}

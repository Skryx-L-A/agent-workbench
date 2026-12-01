//! Time limits as the system takes them.

use std::time::{Duration, Instant};

/// The milliseconds of a time limit for a call of the system: at least 1 (0 means "without a limit" for `SO_RCVTIMEO` and
/// `SO_SNDTIMEO`, and "do not wait" for `WaitForSingleObject`), at most `u32::MAX - 1` (`u32::MAX` is `INFINITE`).
pub(crate) fn millis(d: Duration) -> u32 {
    u32::try_from(d.as_millis())
        .unwrap_or(u32::MAX)
        .clamp(1, u32::MAX - 1)
}

/// The time left until `ende`; `None` when it has passed.
pub(crate) fn rest(ende: Instant) -> Option<Duration> {
    let r = ende.saturating_duration_since(Instant::now());
    if r.is_zero() { None } else { Some(r) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The limit is never 0 and never `INFINITE`.
    #[test]
    fn grenzen_der_millisekunden() {
        assert_eq!(millis(Duration::ZERO), 1);
        assert_eq!(millis(Duration::from_micros(10)), 1);
        assert_eq!(millis(Duration::from_millis(1)), 1);
        assert_eq!(millis(Duration::from_millis(3000)), 3000);
        assert_eq!(
            millis(Duration::from_millis(u64::from(u32::MAX))),
            u32::MAX - 1
        );
        assert_eq!(millis(Duration::from_secs(u64::MAX)), u32::MAX - 1);
        assert_eq!(
            millis(Duration::from_millis(u64::from(u32::MAX) - 2)),
            u32::MAX - 2
        );
    }

    /// A passed end leaves nothing; a later one leaves time.
    #[test]
    fn rest_bis_zum_ende() {
        assert_eq!(rest(Instant::now()), None);
        let spaeter = Instant::now() + Duration::from_secs(60);
        assert!(rest(spaeter).is_some_and(|r| r > Duration::from_secs(50)));
    }
}

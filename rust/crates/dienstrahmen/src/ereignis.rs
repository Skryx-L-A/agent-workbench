//! The type of an event in the Windows Application log as a value (contract `windows-einschluss`, section "Dienstrahmen",
//! point 11). The values are those of the Windows SDK (`winnt.h`). Pure; `sys::protokoll_ereignis_von` writes the event.

/// `EVENTLOG_ERROR_TYPE`.
pub const EVENTLOG_ERROR_TYPE: u16 = 1;
/// `EVENTLOG_WARNING_TYPE`.
pub const EVENTLOG_WARNING_TYPE: u16 = 2;

/// The type of one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ereignistyp {
    /// An error (for the holder: the start ended before `SERVICE_RUNNING`).
    Fehler,
    /// A warning (for the platform service: a stage-12 rejection; for the holder: every other line).
    Warnung,
}

impl Ereignistyp {
    /// The value of `wType` of `ReportEventW`.
    #[must_use]
    pub fn wert(self) -> u16 {
        match self {
            Self::Fehler => EVENTLOG_ERROR_TYPE,
            Self::Warnung => EVENTLOG_WARNING_TYPE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two types have the values of the SDK, and they differ.
    #[test]
    fn werte_des_sdk() {
        assert_eq!(Ereignistyp::Fehler.wert(), 1);
        assert_eq!(Ereignistyp::Warnung.wert(), 2);
        assert_eq!(EVENTLOG_ERROR_TYPE, 1);
        assert_eq!(EVENTLOG_WARNING_TYPE, 2);
    }
}

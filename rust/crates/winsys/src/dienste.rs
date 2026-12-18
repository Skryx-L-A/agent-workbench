//! The state of a service as the program `wb` needs it, without the system (package contract, section "Halter einrichten").

/// What the service control manager says about a service, in the three answers a restart needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dienstzustand {
    /// `SERVICE_STOPPED`: no process of the service runs.
    Gestoppt,
    /// `SERVICE_RUNNING`.
    Laeuft,
    /// Everything between: starting, stopping, pausing, continuing, paused, and every value the system adds later. The caller waits
    /// for one of the other two within its time limit.
    Uebergang,
}

/// `SERVICE_STOPPED` of `dwCurrentState`.
pub(crate) const SERVICE_STOPPED: u32 = 1;
/// `SERVICE_RUNNING` of `dwCurrentState`.
pub(crate) const SERVICE_RUNNING: u32 = 4;

/// The state of `dwCurrentState`.
pub(crate) fn zustand(wert: u32) -> Dienstzustand {
    match wert {
        SERVICE_STOPPED => Dienstzustand::Gestoppt,
        SERVICE_RUNNING => Dienstzustand::Laeuft,
        _ => Dienstzustand::Uebergang,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only 1 is stopped and only 4 runs; the pending states (2, 3, 5, 6), paused (7) and unknown values are in between.
    #[test]
    fn nur_eins_und_vier_sind_fest() {
        assert_eq!(zustand(1), Dienstzustand::Gestoppt);
        assert_eq!(zustand(4), Dienstzustand::Laeuft);
        for w in [0, 2, 3, 5, 6, 7, 8, u32::MAX] {
            assert_eq!(zustand(w), Dienstzustand::Uebergang, "{w}");
        }
    }
}

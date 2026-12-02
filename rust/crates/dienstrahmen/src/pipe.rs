//! The pipe of a service without the system: the way each instance is made and the deadlines of a connection. The values of the
//! constants are those of the Windows SDK (`winbase.h`, `winnt.h`).

use std::time::Duration;

/// `PIPE_ACCESS_DUPLEX`: the service reads the request and writes the answer on the same instance.
pub const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
/// `FILE_FLAG_FIRST_PIPE_INSTANCE`: creating the first instance fails when the name exists already (error 5), so nobody who took
/// the name before the service can serve its clients.
pub const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
/// `FILE_FLAG_OVERLAPPED`: every read, write and wait on an instance has a deadline.
pub const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
/// `PIPE_REJECT_REMOTE_CLIENTS`: only clients on this machine.
pub const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x0000_0008;
/// `PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT` are 0; the line has its own end (the LF).
pub const PIPE_ART: u32 = PIPE_REJECT_REMOTE_CLIENTS;
/// `PIPE_UNLIMITED_INSTANCES`; a service limits the connections it serves at a time itself (its admission).
pub const PIPE_UNLIMITED_INSTANCES: u32 = 255;
/// The buffer sizes of an instance (advisory): one line of a request and one answer.
pub const PUFFER: u32 = 8192;

/// The open mode of an instance: the first one with [`FILE_FLAG_FIRST_PIPE_INSTANCE`], every later one without it (the flag
/// would let a later instance of the own pipe fail).
#[must_use]
pub fn oeffnungsart(erste: bool) -> u32 {
    if erste { OEFFNUNG_ERSTE } else { OEFFNUNG }
}

/// The open mode of every later instance (the flags have no bit in common, so the sum is their union; with `|` the mutation
/// gate would see an equivalent mutant `^`).
const OEFFNUNG: u32 = PIPE_ACCESS_DUPLEX + FILE_FLAG_OVERLAPPED;
/// The open mode of the first instance.
const OEFFNUNG_ERSTE: u32 = OEFFNUNG + FILE_FLAG_FIRST_PIPE_INSTANCE;

/// The deadline of writing one answer.
pub const SCHREIBFRIST: Duration = Duration::from_secs(3);

/// The pause between two tries of the next instance: the instance before stays open meanwhile, so the name stays taken.
pub const NAECHSTE_MS: u32 = 100;

/// The pause after a client that went away before it was served, before the next wait for a client.
pub const FEHLER_MS: u32 = 10;

/// `INFINITE`.
pub const UNENDLICH: u32 = 0xFFFF_FFFF;

/// The milliseconds of `rest` for a wait, rounded up, so that a wait never ends before its deadline; at most `INFINITE - 1`, so
/// that a deadline never becomes an endless wait.
#[must_use]
pub fn ms(rest: Duration) -> u32 {
    u32::try_from(rest.as_micros().div_ceil(1000)).unwrap_or(UNENDLICH - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oeffnungsart_nur_die_erste_exklusiv() {
        assert_eq!(oeffnungsart(true), 0x4008_0003);
        assert_eq!(oeffnungsart(false), 0x4000_0003);
        assert_eq!(
            oeffnungsart(true) & FILE_FLAG_FIRST_PIPE_INSTANCE,
            FILE_FLAG_FIRST_PIPE_INSTANCE
        );
        assert_eq!(oeffnungsart(false) & FILE_FLAG_FIRST_PIPE_INSTANCE, 0);
        assert_eq!(PIPE_ART, 8);
    }

    #[test]
    fn ms_aufgerundet_und_begrenzt() {
        assert_eq!(ms(Duration::ZERO), 0);
        assert_eq!(ms(Duration::from_micros(1)), 1);
        assert_eq!(ms(Duration::from_micros(1000)), 1);
        assert_eq!(ms(Duration::from_micros(1001)), 2);
        assert_eq!(ms(Duration::from_secs(3)), 3000);
        assert_eq!(ms(Duration::from_secs(u64::from(u32::MAX))), 0xFFFF_FFFE);
        assert_eq!(ms(Duration::from_millis(0xFFFF_FFFE)), 0xFFFF_FFFE);
        assert_eq!(ms(Duration::from_millis(0xFFFF_FFFD)), 0xFFFF_FFFD);
    }
}

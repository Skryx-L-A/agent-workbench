//! The frames on the socket (contract section 5): `[n: u32 big endian][art: u8][payload: n - 1 bytes]`.
//!
//! The codec (length, largest size, writing and reading) lives in the crate `rahmen`, shared with the bridge and the runner. This
//! module holds the kinds of the service and re-exports what the service uses of the codec.

pub(crate) use ::rahmen::{Eingang, rahmen};

/// Into the service: an event of the view (JSON object).
pub(crate) const A_EREIGNIS: u8 = 0x01;
/// Into the service, test mode: set the clock.
pub(crate) const A_UHR: u8 = 0x10;
/// Both ways, test mode: a viewer that takes nothing (in), and the receipt (out).
pub(crate) const A_STUMM: u8 = 0x11;
/// Both ways, test mode: the state (out carries JSON).
pub(crate) const A_ZUSTAND: u8 = 0x12;
/// Into the service, test mode: the core is built anew.
pub(crate) const A_KERNFEHLER: u8 = 0x13;
/// A message into the inbox of a session (contract, Nachtrag 08.12.2026, DI-R7 point 2): only in the test mode and with `lauf`.
pub(crate) const A_EINGANG: u8 = 0x14;
/// Out: a raster frame of `rasterauszug`.
pub(crate) const A_RASTER: u8 = 0x05;
/// Out: a message of the core.
pub(crate) const A_NACHRICHT: u8 = 0x06;
/// Out: the core rejected an event of this viewer.
pub(crate) const A_ABLEHNUNG: u8 = 0x07;
/// Out: a protocol error, the connection ends.
pub(crate) const A_FEHLER: u8 = 0x08;

#[cfg(test)]
mod tests {
    use super::*;

    /// The service, the bridge and the runner build the same bytes: the table is spelled out by hand and the same in the crate
    /// `rahmen` and in `bruecke`.
    #[test]
    fn bytes_der_leitung() {
        let mittel = vec![b'm'; 300];
        let gross = vec![b'g'; 70_000];
        let faelle: [(u8, &[u8], [u8; 4]); 5] = [
            (1, &b""[..], [0, 0, 0, 1]),
            (6, &b"ab"[..], [0, 0, 0, 3]),
            (0x11, &b""[..], [0, 0, 0, 1]),
            (7, &mittel[..], [0, 0, 1, 45]),
            (8, &gross[..], [0, 1, 0x11, 0x71]),
        ];
        for (art, nutzlast, kopf) in faelle {
            let mut soll = kopf.to_vec();
            soll.push(art);
            soll.extend_from_slice(nutzlast);
            assert_eq!(rahmen(art, nutzlast), soll, "art {art}");
        }
    }

    /// What the service writes, the codec reads back: one frame through `Eingang`.
    #[test]
    fn rahmen_des_dienstes_wird_gelesen() {
        let mut e = Eingang::default();
        e.anhaengen(&rahmen(A_NACHRICHT, b"{}"));
        assert_eq!(e.naechster(), Ok(Some((A_NACHRICHT, b"{}".to_vec()))));
    }
}

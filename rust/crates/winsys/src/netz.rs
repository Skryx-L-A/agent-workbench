//! The address of an exclusive TCP listener, without the system: only loopback (contract windows-einschluss, "Weiterleiter
//! und Sitzungsports", rule 3: each forwarder binds `127.0.0.1` and `[::1]`).

use std::net::{Ipv4Addr, SocketAddr};

use crate::Fehler;

/// Whether `addr` may carry an exclusive listener: exactly `127.0.0.1`, or `::1` with flow information 0 and scope 0, the two
/// addresses of rule 3. The rest of `127.0.0.0/8` (such as `127.0.0.2`) is refused: a listener there and a client of
/// `127.0.0.1` would meet different sockets. An IPv4-mapped address (`::ffff:127.0.0.1`), the wildcard addresses, every other
/// address and a scope are refused too.
/// The port may be 0 (the system picks one).
///
/// # Errors
/// [`Fehler::Form`] for every other address.
pub(crate) fn loopback(addr: &SocketAddr) -> Result<(), Fehler> {
    let gut = match addr {
        SocketAddr::V4(a) => *a.ip() == Ipv4Addr::LOCALHOST,
        SocketAddr::V6(a) => a.ip().is_loopback() && a.flowinfo() == 0 && a.scope_id() == 0,
    };
    if gut { Ok(()) } else { Err(Fehler::Form) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv6Addr, SocketAddrV6};

    /// Loopback of both families passes, with port 0 and a fixed port; every other address is refused.
    #[test]
    fn nur_loopback() {
        for gut in [
            "127.0.0.1:0",
            "127.0.0.1:4242",
            "127.0.0.1:65535",
            "[::1]:0",
            "[::1]:4242",
        ] {
            let a: SocketAddr = gut.parse().expect("address");
            assert_eq!(loopback(&a), Ok(()), "{gut}");
        }
        // the rest of 127.0.0.0/8 is form, as rule 3 names 127.0.0.1 alone (the first two passed under the older, wider rule)
        for falsch in [
            "127.1.2.3:80",
            "127.255.255.255:65535",
            "127.0.0.2:0",
            "127.0.0.0:0",
            "0.0.0.0:0",
            "0.0.0.0:4242",
            "128.0.0.1:0",
            "126.255.255.255:0",
            "10.0.0.1:0",
            "192.0.2.2:0",
            "255.255.255.255:0",
            "[::]:0",
            "[::ffff:127.0.0.1]:0",
            "[::127.0.0.1]:0",
            "[::2]:0",
            "[fe80::1]:0",
            "[2001:db8::1]:0",
        ] {
            let a: SocketAddr = falsch.parse().expect("address");
            assert_eq!(loopback(&a), Err(Fehler::Form), "{falsch}");
        }
        // `::1` with a scope or flow information is refused, the counter probe without both passes
        let mit_scope = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 1));
        let mit_fluss = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 7, 0));
        let ohne = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0));
        assert_eq!(loopback(&mit_scope), Err(Fehler::Form));
        assert_eq!(loopback(&mit_fluss), Err(Fehler::Form));
        assert_eq!(loopback(&ohne), Ok(()));
        assert_eq!(
            loopback(&SocketAddr::from((Ipv4Addr::LOCALHOST, 1))),
            Ok(())
        );
    }
}

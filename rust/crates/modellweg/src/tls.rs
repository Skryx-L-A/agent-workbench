//! TLS to the target (contract 8, section 6): the truststore of the system, never a fixed CA bundle; host name and chain
//! are checked against the host of the target. The rest of the crate sees only the trait [`Tls`], so the library below can
//! change without touching the way to the target.

use crate::ziel::{LeseSchreib, Zielfehler, Zielsockel};

/// What the check of the target's certificate found (`mw.ziel_tls`, the message of the answer tells them apart).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsArt {
    /// The chain does not lead to a root of the truststore of the system (unknown CA, expired, self-signed and the like).
    Kette,
    /// The chain is trusted, but the certificate does not name the host of the target.
    Hostname,
}

/// Sorts the text of a failed handshake. Only a failed check of the certificate counts as TLS (`Some`); any other failure
/// (reset, protocol, deadline) stays `None`, that is `mw.ziel_nicht_erreichbar`. The text is the one of OpenSSL (Linux):
/// `certificate verify failed` with the verify result in brackets, `hostname mismatch` for a wrong name.
#[must_use]
pub fn tls_art(text: &str) -> Option<TlsArt> {
    let t = text.to_ascii_lowercase();
    if t.contains("hostname mismatch") {
        Some(TlsArt::Hostname)
    } else if t.contains("certificate verify failed") {
        Some(TlsArt::Kette)
    } else {
        None
    }
}

/// Wraps an open TCP connection into TLS for a host.
pub trait Tls: Send + Sync {
    /// The handshake on `tcp` with the name `host` (SNI, check of name and chain). The limits of `tcp` hold for each
    /// read and write of the handshake and of the stream on top of it.
    ///
    /// # Errors
    /// [`Zielfehler::Tls`] when the check of the certificate fails, else [`Zielfehler::NichtErreichbar`].
    fn umhuellen(&self, tcp: Zielsockel, host: &str) -> Result<Box<dyn LeseSchreib>, Zielfehler>;
}

/// TLS of the system through `native-tls`: OpenSSL with its default trust paths on Linux, Security.framework on macOS.
pub struct SystemTls {
    verbinder: native_tls::TlsConnector,
}

impl SystemTls {
    /// A connector with the trust of the system and at least TLS 1.2.
    ///
    /// # Errors
    /// The library cannot build a connector.
    pub fn neu() -> std::io::Result<Self> {
        native_tls::TlsConnector::builder()
            .min_protocol_version(Some(native_tls::Protocol::Tlsv12))
            .build()
            .map(|verbinder| Self { verbinder })
            .map_err(std::io::Error::other)
    }
}

impl Tls for SystemTls {
    fn umhuellen(&self, tcp: Zielsockel, host: &str) -> Result<Box<dyn LeseSchreib>, Zielfehler> {
        match self.verbinder.connect(host, tcp) {
            Ok(strom) => Ok(Box::new(strom)),
            Err(e) => {
                Err(tls_art(&e.to_string()).map_or(Zielfehler::NichtErreichbar, Zielfehler::Tls))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TlsArt, tls_art};

    /// The texts of OpenSSL 3 and 1.1 for the two failed checks; any other failure is no TLS code.
    #[test]
    fn the_text_of_a_failed_handshake_names_chain_or_host_name() {
        let kette = "error:0A000086:SSL routines:tls_post_process_server_certificate:certificate verify failed:../ssl/statem/statem_clnt.c:1889: (unable to get local issuer certificate)";
        let name = "error:0A000086:SSL routines:tls_post_process_server_certificate:certificate verify failed:../ssl/statem/statem_clnt.c:1889: (hostname mismatch)";
        assert_eq!(tls_art(kette), Some(TlsArt::Kette));
        assert_eq!(tls_art(name), Some(TlsArt::Hostname));
        assert_eq!(
            tls_art("certificate verify failed (Hostname mismatch)"),
            Some(TlsArt::Hostname)
        );
        assert_eq!(tls_art("Connection reset by peer (os error 104)"), None);
        assert_eq!(tls_art("unexpected EOF"), None);
    }
}

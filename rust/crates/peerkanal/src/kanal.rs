//! The channel name of the local way of the app window (contract `dienst`, DI-L11 point 1; Entscheid des Orchestrators,
//! 16.12.2026). One source for the writer of the start file of the service (`wb laufordner anlegen`) and for the client (the app
//! window), so that both reach the same name.
//!
//! - Linux and macOS: [`FENSTER_UNIX`], the socket `<socket.ordner>/fenster.sock`.
//! - Windows: `werkbank-fenster-` and the first 16 hex digits (lower case) of SHA-256 over the SID of the person in the text form of
//!   `ConvertSidToStringSidW` (ASCII, upper-case `S`, no line end), unchanged. The name is no right: the SID is public, another
//!   account can take the name first (the service then ends with exit 3, `pk.name_belegt`), and the client checks the identity of
//!   the server (contract `peerkanal`). The module has no system call and no `unsafe`; it moves as one file.

/// The channel name under Linux and macOS.
pub const FENSTER_UNIX: &str = "fenster";

/// The prefix of the channel name under Windows.
pub const FENSTER_WINDOWS_ANFANG: &str = "werkbank-fenster-";

/// The number of hex digits of the digest in the channel name under Windows.
pub const FENSTER_WINDOWS_HEX: usize = 16;

/// The channel name under Windows for the SID `sid_text`, hashed exactly as given (no change of case, no trimming). The caller
/// passes the text of the system (`ConvertSidToStringSidW`), never a text typed by a person.
#[must_use]
pub fn fenster_windows(sid_text: &str) -> String {
    let hash = formate::kette::sha256_hex(sid_text.as_bytes());
    format!("{FENSTER_WINDOWS_ANFANG}{}", &hash[..FENSTER_WINDOWS_HEX])
}

/// The channel name of the app window on this system: under Windows [`fenster_windows`] of `sid_text`, elsewhere
/// [`FENSTER_UNIX`] (the SID is not read).
#[must_use]
pub fn fenster(sid_text: &str) -> String {
    if cfg!(windows) {
        fenster_windows(sid_text)
    } else {
        FENSTER_UNIX.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::{FENSTER_UNIX, fenster, fenster_windows};
    use crate::Kanalname;

    /// The test values of the addendum DI-L11 (measured with `printf '%s' '<sid>' | shasum -a 256`).
    #[test]
    fn die_pruefwerte_des_vertrags() {
        assert_eq!(
            fenster_windows("S-1-5-21-1-2-3-1001"),
            "werkbank-fenster-c169ebe52e9c0ba4"
        );
        assert_eq!(
            fenster_windows("S-1-5-21-1-2-3-1002"),
            "werkbank-fenster-bf923dcfaa98b42d"
        );
    }

    /// The text is hashed unchanged: lower case or a line end gives another name (the caller passes the text of the system).
    #[test]
    fn der_text_wird_nicht_umgeformt() {
        let gross = fenster_windows("S-1-5-21-1-2-3-1001");
        assert_ne!(fenster_windows("s-1-5-21-1-2-3-1001"), gross);
        assert_ne!(fenster_windows("S-1-5-21-1-2-3-1001\n"), gross);
        assert_ne!(fenster_windows(" S-1-5-21-1-2-3-1001"), gross);
    }

    /// Every name has the form of a channel of this crate: 33 characters under Windows, `fenster` elsewhere.
    #[test]
    fn jeder_name_ist_ein_kanalname() {
        let laengste = "S-1-5-21-4294967295-4294967295-4294967295-4294967295";
        for sid in ["S-1-5-21-1-2-3-1001", laengste, ""] {
            let name = fenster_windows(sid);
            assert_eq!(name.len(), 33, "{name}");
            assert!(Kanalname::neu(&name).is_ok(), "{name}");
        }
        assert!(Kanalname::neu(FENSTER_UNIX).is_ok());
        assert_ne!(fenster_windows("S-1-5-21-1-2-3-1001"), FENSTER_UNIX);
    }

    /// The name of this system.
    #[test]
    fn der_name_dieses_systems() {
        let sid = "S-1-5-21-1-2-3-1001";
        if cfg!(windows) {
            assert_eq!(fenster(sid), fenster_windows(sid));
        } else {
            assert_eq!(fenster(sid), FENSTER_UNIX);
            assert_eq!(fenster(""), FENSTER_UNIX);
        }
    }
}

//! The path of the search socket under macOS (version 2, section 3.2): `<T>wbs/<h16>/such.sock`.

use super::{SUN_PATH_MAX, kennung_gut, posixpfad};

/// The temp folder of the user (`confstr(_CS_DARWIN_USER_TEMP_DIR)`, resolved) begins with this.
pub const TEMP_ANFANG: &str = "/private/var/folders/";

/// Why the path of the search socket cannot be formed. The codes are the words of the cases of the form `sockpfad`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SockpfadFehler {
    /// The temp folder does not begin with [`TEMP_ANFANG`], has no `/` at the end or is no POSIX path.
    OrtFremd,
    /// The session breaks the identifier form.
    SitzungForm,
    /// The path would have more than 103 bytes.
    ZuLang,
}

impl SockpfadFehler {
    /// The word of the cases.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            SockpfadFehler::OrtFremd => "ort_fremd",
            SockpfadFehler::SitzungForm => "sitzung_form",
            SockpfadFehler::ZuLang => "zu_lang",
        }
    }
}

/// The path of the search socket of a session: `<temp>wbs/<h16>/such.sock`, where `<h16>` are the first 16 characters of
/// the small hex form of SHA-256 over the identifier of the session (UTF-8). The length is counted in bytes of UTF-8
/// (version 2, section 3.1).
///
/// # Errors
/// [`SockpfadFehler`] in the order: place, session, length.
pub fn such_socket_pfad(temp: &str, sitzung: &str) -> Result<String, SockpfadFehler> {
    let Some(ohne) = temp.strip_suffix('/') else {
        return Err(SockpfadFehler::OrtFremd);
    };
    if !temp.starts_with(TEMP_ANFANG) || !posixpfad(ohne) {
        return Err(SockpfadFehler::OrtFremd);
    }
    if !kennung_gut(sitzung) {
        return Err(SockpfadFehler::SitzungForm);
    }
    let hash = formate::kette::sha256_hex(sitzung.as_bytes());
    let pfad = format!("{temp}wbs/{}/such.sock", &hash[..16]);
    if pfad.len() > SUN_PATH_MAX {
        return Err(SockpfadFehler::ZuLang);
    }
    Ok(pfad)
}

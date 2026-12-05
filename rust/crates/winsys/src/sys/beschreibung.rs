//! The security descriptor of an open file as bytes: owner and access list, as a copy of the self-relative form that
//! `GetSecurityInfo` returns, for a caller that judges it with a pure rule of this crate (such as `regel::kette_datei`). The form
//! of the copy is checked on every system; the call is `GetSecurityInfo` under Windows, the one `unsafe` place of this file, and
//! the fixed error [`Fehler::System`] on every other system.

use std::fs::File;

use crate::Fehler;
use crate::liste;

/// Owner and access list of the open handle `datei` (opened with `READ_CONTROL`), as a copy of its self-relative security
/// descriptor. The copy is returned only when it is whole and consistent: the reader of this crate takes it with its owner and
/// its list.
///
/// # Errors
/// [`Fehler::System`] outside Windows; [`Fehler::Offen`] for a descriptor that is not whole or not consistent; the Win32 error
/// of the call under Windows.
pub fn beschreibung_von(datei: &File) -> Result<Vec<u8>, Fehler> {
    form(lesen(datei)?)
}

/// The form check of a copy: the bytes pass only when the reader of this crate takes them as a self-relative descriptor.
fn form(bytes: Vec<u8>) -> Result<Vec<u8>, Fehler> {
    liste::beschreibung_lesen(&bytes)?;
    Ok(bytes)
}

/// One read of the descriptor of `datei` under Windows. Left out of the mutation run: the gate runs on Linux, where no target
/// compiles this function, so no test there can fail for a change in it; its test runs on the Windows test machine. The
/// attribute is never active (`unix` and `windows` exclude each other); cargo-mutants reads it from the source.
#[cfg(windows)]
#[cfg_attr(unix, mutants::skip)]
fn lesen(datei: &File) -> Result<Vec<u8>, Fehler> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, GetSecurityDescriptorLength, OWNER_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR,
    };

    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: `datei` is an open handle for the call; only owner and list are asked for, into `sd`, which the system allocates
    // and which is freed below with LocalFree after its bytes are copied.
    let rc = unsafe {
        GetSecurityInfo(
            datei.as_raw_handle().cast(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut sd,
        )
    };
    if rc != 0 {
        return Err(Fehler::aus_win32(rc));
    }
    if sd.is_null() {
        return Err(Fehler::Offen);
    }
    // SAFETY: `sd` is the valid self-relative descriptor of the call above; its length covers it whole, the copy reads exactly
    // that many bytes, and the descriptor is freed once afterwards.
    let kopie = unsafe {
        let n = GetSecurityDescriptorLength(sd) as usize;
        let kopie = std::slice::from_raw_parts(sd.cast::<u8>(), n).to_vec();
        LocalFree(sd);
        kopie
    };
    Ok(kopie)
}

#[cfg(not(windows))]
#[allow(clippy::unnecessary_wraps, reason = "the form of the Windows call")]
fn lesen(_datei: &File) -> Result<Vec<u8>, Fehler> {
    Err(Fehler::System)
}

#[cfg(test)]
mod tests {
    use super::{beschreibung_von, form};
    use crate::Fehler;
    use crate::liste::tests::{acl, eintrag, nutzer, sd};

    /// The form check on every system: a whole descriptor passes unchanged; a cut, an absolute or an empty one is refused.
    #[test]
    fn the_form_of_a_copy() {
        let ganz = sd(
            Some(&nutzer()),
            0,
            Some(&acl(&[eintrag(0, 0, 0x1F_01FF, &nutzer())])),
        );
        assert_eq!(form(ganz.clone()), Ok(ganz.clone()));
        let ohne_liste = sd(Some(&nutzer()), 0, None);
        assert_eq!(form(ohne_liste.clone()), Ok(ohne_liste));
        assert_eq!(form(ganz[..ganz.len() - 1].to_vec()), Err(Fehler::Offen));
        let mut absolut = ganz;
        absolut[3] &= 0x7F;
        assert_eq!(form(absolut), Err(Fehler::Offen));
        assert_eq!(form(Vec::new()), Err(Fehler::Offen));
        assert_eq!(form(vec![0]), Err(Fehler::Offen));
        assert_eq!(form(vec![1]), Err(Fehler::Offen));
    }

    /// An own file in the temporary folder of the system, with a name no other test takes; it is removed when the value drops.
    /// The tests open it instead of a file of the source tree, which a build on another machine does not carry.
    struct Probedatei(std::path::PathBuf);

    impl Probedatei {
        fn neu(name: &str) -> Self {
            let zeit = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let pfad = std::env::temp_dir().join(format!(
                "winsys-beschreibung-{name}-{}-{zeit}",
                std::process::id()
            ));
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&pfad)
                .expect("create");
            Self(pfad)
        }

        fn oeffnen(&self) -> std::fs::File {
            std::fs::File::open(&self.0).expect("open")
        }
    }

    impl Drop for Probedatei {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// Outside Windows an open file gives the fixed error, never bytes.
    #[cfg(not(windows))]
    #[test]
    fn outside_windows_the_fixed_error() {
        let probe = Probedatei::neu("aussen");
        let datei = probe.oeffnen();
        assert_eq!(beschreibung_von(&datei), Err(Fehler::System));
    }

    /// Under Windows (a case of the VM): the descriptor of an own file in the temporary folder has an owner and a list, and its
    /// bytes are those the reader of this crate takes.
    #[cfg(windows)]
    #[test]
    fn under_windows_owner_and_list_of_a_file() {
        let probe = Probedatei::neu("windows");
        let datei = probe.oeffnen();
        let bytes = beschreibung_von(&datei).expect("descriptor");
        let s = crate::liste::beschreibung_lesen(&bytes).expect("form");
        assert!(s.besitzer.is_some());
        assert!(s.liste.is_some());
    }
}

//! The profile folder of a person by the SID, for an elevated program that does not run as that person (decision of the
//! orchestrator, 11.12.2026: the program `wb` writes `lauf.json` for each person, with paths below the folder of the person).
//! The folder comes from the value `ProfileImagePath` of the key of the SID below `ProfileList` of `HKEY_LOCAL_MACHINE`. The
//! registry, the drive of the folder of Windows and the file system come over a seam ([`Naht`]), so that every rule here is
//! tested on every system.

use crate::Fehler;
use crate::sid::Sid;

/// The value of the key of a SID below [`crate::ort::PROFILLISTE`] that names the profile folder of that account.
pub(crate) const PROFILBILD_WERT: &str = "ProfileImagePath";

/// `REG_EXPAND_SZ` of `winnt.h`, the one type the value may have. `sys::windows` checks at compile time that it equals the
/// constant of `windows-sys`.
pub(crate) const REG_EXPAND_SZ: u32 = 2;

/// What the system gives to [`profil_von`].
pub(crate) trait Naht {
    /// The raw value `name` of the key `schluessel` below `HKEY_LOCAL_MACHINE`, read without expansion: its type and its text up
    /// to the first NUL. `Ok(None)` when the key or the value does not exist.
    ///
    /// # Errors
    /// [`Fehler::Os`] for every other failure of the system; [`Fehler::Form`] for a text that is no UTF-16.
    fn wert(&self, schluessel: &str, name: &str) -> Result<Option<(u32, String)>, Fehler>;

    /// The drive of the folder of Windows of the system, such as `C:` ([`crate::ort::laufwerk`]).
    ///
    /// # Errors
    /// As [`crate::windows_ordner`].
    fn laufwerk(&self) -> Result<String, Fehler>;

    /// Whether the entry `ebene` is a reparse point (link, junction, mount point), looked at without following it.
    ///
    /// # Errors
    /// [`Fehler::Fehlt`] for a missing entry; [`Fehler::Os`] otherwise.
    fn umgelenkt(&self, ebene: &str) -> Result<bool, Fehler>;

    /// Opens the folder `pfad` and checks that its canonical path is `pfad` ([`crate::nicht_umgelenkt`]).
    ///
    /// # Errors
    /// [`Fehler::Umgelenkt`], [`Fehler::Art`], [`Fehler::Fehlt`] or [`Fehler::Os`].
    fn kanonisch(&self, pfad: &str) -> Result<(), Fehler>;
}

/// The profile folder of the account `sid`, as [`crate::profil_von`] describes it.
///
/// # Errors
/// As [`crate::profil_von`].
pub(crate) fn profil_von(naht: &impl Naht, sid: &Sid) -> Result<std::path::PathBuf, Fehler> {
    let schluessel = format!(r"{}\{}", crate::ort::PROFILLISTE, sid.text());
    let (typ, roh) = naht
        .wert(&schluessel, PROFILBILD_WERT)?
        .ok_or(Fehler::ProfilFehlt)?;
    if typ != REG_EXPAND_SZ {
        return Err(Fehler::Form);
    }
    let pfad = crate::ort::programmdaten_aus(&roh, &naht.laufwerk()?)?;
    let mut ebenen = crate::freigabe::elternordner(&pfad)?;
    ebenen.reverse();
    ebenen.push(pfad.clone());
    for ebene in &ebenen {
        if naht.umgelenkt(ebene)? {
            return Err(Fehler::Umgelenkt);
        }
    }
    naht.kanonisch(&pfad)?;
    Ok(std::path::PathBuf::from(pfad))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const SID: &str = "S-1-5-21-1-2-3-1001";

    /// A registry with one value, a drive `C:`, a file system whose reparse points are `umgelenkt`, and a log of the calls.
    struct Attrappe {
        wert: Option<(u32, String)>,
        umgelenkt: Vec<&'static str>,
        kanonisch: Result<(), Fehler>,
        rufe: RefCell<Vec<String>>,
    }

    impl Attrappe {
        fn mit(typ: u32, text: &str) -> Self {
            Attrappe {
                wert: Some((typ, text.to_owned())),
                umgelenkt: Vec::new(),
                kanonisch: Ok(()),
                rufe: RefCell::new(Vec::new()),
            }
        }
    }

    impl Naht for Attrappe {
        fn wert(&self, schluessel: &str, name: &str) -> Result<Option<(u32, String)>, Fehler> {
            self.rufe
                .borrow_mut()
                .push(format!("wert {schluessel} {name}"));
            Ok(self.wert.clone())
        }
        fn laufwerk(&self) -> Result<String, Fehler> {
            Ok("C:".to_owned())
        }
        fn umgelenkt(&self, ebene: &str) -> Result<bool, Fehler> {
            self.rufe.borrow_mut().push(format!("ebene {ebene}"));
            Ok(self.umgelenkt.contains(&ebene))
        }
        fn kanonisch(&self, pfad: &str) -> Result<(), Fehler> {
            self.rufe.borrow_mut().push(format!("kanonisch {pfad}"));
            self.kanonisch
        }
    }

    fn von(a: &Attrappe) -> Result<std::path::PathBuf, Fehler> {
        profil_von(a, &Sid::aus_text(SID).expect("form"))
    }

    /// A valid value: the key of the SID is read, every level from the root down is looked at, then the folder is opened.
    #[test]
    fn gueltig() {
        let a = Attrappe::mit(REG_EXPAND_SZ, r"C:\Users\anna");
        assert_eq!(von(&a), Ok(r"C:\Users\anna".into()));
        assert_eq!(
            *a.rufe.borrow(),
            [
                format!(
                    r"wert SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\{SID} ProfileImagePath"
                ),
                r"ebene C:\".to_owned(),
                r"ebene C:\Users".to_owned(),
                r"ebene C:\Users\anna".to_owned(),
                r"kanonisch C:\Users\anna".to_owned(),
            ]
        );
    }

    /// No key or no value: the person never signed in on this machine.
    #[test]
    fn eintrag_fehlt() {
        let mut a = Attrappe::mit(REG_EXPAND_SZ, "");
        a.wert = None;
        assert_eq!(von(&a), Err(Fehler::ProfilFehlt));
        assert_eq!(a.rufe.borrow().len(), 1, "nothing after the registry");
    }

    /// Only `REG_EXPAND_SZ` counts: `REG_SZ` (1), `REG_BINARY` (3), `REG_DWORD` (4) and `REG_MULTI_SZ` (7) are errors.
    #[test]
    fn falscher_typ() {
        for typ in [0, 1, 3, 4, 7, 11] {
            let a = Attrappe::mit(typ, r"C:\Users\anna");
            assert_eq!(von(&a), Err(Fehler::Form), "{typ}");
            assert_eq!(a.rufe.borrow().len(), 1, "{typ}");
        }
    }

    /// `%SystemDrive%` (in any ASCII case) is the drive of the folder of Windows; no other variable is expanded, and none comes
    /// from the environment of the process.
    #[test]
    fn mit_systemlaufwerk() {
        for roh in [r"%SystemDrive%\Users\anna", r"%systemdrive%\Users\anna"] {
            assert_eq!(
                von(&Attrappe::mit(REG_EXPAND_SZ, roh)),
                Ok(r"C:\Users\anna".into()),
                "{roh}"
            );
        }
        for roh in [
            r"%USERPROFILE%",
            r"%SystemRoot%\system32\config\systemprofile",
            r"%SystemDrive%\Users\%USERNAME%",
            r"%HOMEDRIVE%\Users\anna",
        ] {
            assert_eq!(
                von(&Attrappe::mit(REG_EXPAND_SZ, roh)),
                Err(Fehler::Form),
                "{roh}"
            );
        }
    }

    /// A relative value, a drive without a backslash, an empty value and a value with `..` are errors.
    #[test]
    fn relativer_pfad() {
        for roh in [
            r"Users\anna",
            r"C:Users\anna",
            r"\Users\anna",
            "",
            r"C:\Users\..\anna",
            r"C:\Users\anna\",
        ] {
            let a = Attrappe::mit(REG_EXPAND_SZ, roh);
            assert_eq!(von(&a), Err(Fehler::Form), "{roh}");
            assert_eq!(a.rufe.borrow().len(), 1, "{roh}");
        }
    }

    /// A share, a device path and a value on another drive than the one of Windows are errors; nothing is opened.
    #[test]
    fn unc_pfad() {
        for roh in [
            r"\\server\profile\anna",
            r"\\?\UNC\server\profile\anna",
            r"\\?\C:\Users\anna",
            r"\\.\C:\Users\anna",
            r"%SystemDrive%\..\server\anna",
            r"D:\Users\anna",
        ] {
            let a = Attrappe::mit(REG_EXPAND_SZ, roh);
            assert_eq!(von(&a), Err(Fehler::Form), "{roh}");
            assert_eq!(a.rufe.borrow().len(), 1, "{roh}");
        }
    }

    /// A reparse point on any level, the root included, is a redirection, also when the folder itself opens canonically; the
    /// folder is not opened then. A canonical path that differs is one as well.
    #[test]
    fn reparse_punkt() {
        for ebene in [r"C:\", r"C:\Users", r"C:\Users\anna"] {
            let mut a = Attrappe::mit(REG_EXPAND_SZ, r"C:\Users\anna");
            a.umgelenkt = vec![ebene];
            assert_eq!(von(&a), Err(Fehler::Umgelenkt), "{ebene}");
            assert!(
                !a.rufe.borrow().iter().any(|r| r.starts_with("kanonisch")),
                "{ebene}"
            );
        }
        let mut a = Attrappe::mit(REG_EXPAND_SZ, r"C:\Users\anna");
        a.kanonisch = Err(Fehler::Umgelenkt);
        assert_eq!(von(&a), Err(Fehler::Umgelenkt));
    }
}

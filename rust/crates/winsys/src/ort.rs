//! The places of the system without the system (decision of the orchestrator, 02.12.2026: the place never comes from the
//! environment): the drive of the Windows folder, the folder `%ProgramData%` from the raw value of the registry, the volume of
//! an open handle against the one of the Windows folder, and an own target of a drive in the logon session against the global
//! one.
//!
//! Measured in a Windows 11 VM (02.12.2026): `SHGetKnownFolderPath(FOLDERID_ProgramData)` follows `%SystemDrive%` of the process;
//! with `SystemDrive=W:` it named `W:\ProgramData`, so a standard account chose the folder of its own configuration. Here only the
//! raw value counts, and only `%SystemDrive%` in it is replaced, by the drive of the Windows folder of the system.

use crate::Fehler;

/// The variable that the raw value of `ProgramData` may name, as Windows writes it (`%SystemDrive%\ProgramData`). The name is
/// compared without regard to ASCII case, as Windows compares the names of variables.
pub(crate) const SYSTEMLAUFWERK: &str = "%SystemDrive%";

/// The key below `HKEY_LOCAL_MACHINE` that holds the raw value of the folder `%ProgramData%`.
pub(crate) const PROFILLISTE: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";

/// The name of that value.
pub(crate) const PROGRAMMDATEN_WERT: &str = "ProgramData";

/// The value of the same key that names the folder of the profiles (`%SystemDrive%\Users`): the installer folders of the
/// grants are it and the root of its drive.
pub(crate) const PROFILE_WERT: &str = "ProfilesDirectory";

/// The drive of the Windows folder `windows` as the system names it (`GetSystemWindowsDirectoryW`): `C:` of `C:\Windows`. Only an
/// upper-case or lower-case ASCII letter, a colon and a backslash count; the letter is given in upper case.
///
/// # Errors
/// [`Fehler::Form`] for every other form (a UNC share, a device path, a relative path, an empty text).
pub(crate) fn laufwerk(windows: &str) -> Result<String, Fehler> {
    let mut z = windows.chars();
    match (z.next(), z.next(), z.next()) {
        (Some(b), Some(':'), Some('\\')) if b.is_ascii_alphabetic() => {
            Ok(format!("{}:", b.to_ascii_uppercase()))
        }
        _ => Err(Fehler::Form),
    }
}

/// The folder `%ProgramData%` from the raw value `roh` of the registry (the value read without expansion) and the drive
/// `laufwerk` of the Windows folder ([`laufwerk`]). Two forms count:
/// - `%SystemDrive%\<rest>`: the variable is replaced by `laufwerk`, nothing else is expanded;
/// - a fixed path `<letter>:\<rest>` whose letter is the one of `laufwerk` (an administrator moved the folder on that volume).
///
/// The rest holds no `%`, and the result has the form of [`crate::windows_pfad`] (no share, no stream, no device path, no `..`).
///
/// # Errors
/// [`Fehler::Form`] for every other value: another variable, a second variable, an empty or relative value, a share, another drive
/// than the one of Windows, a value with a closing backslash. Fail closed: such a machine needs a decision, not a guess.
pub(crate) fn programmdaten_aus(roh: &str, laufwerk: &str) -> Result<String, Fehler> {
    let laufwerk = self::laufwerk(&format!("{laufwerk}\\"))?;
    let pfad = match roh.get(..SYSTEMLAUFWERK.len()) {
        Some(kopf) if kopf.eq_ignore_ascii_case(SYSTEMLAUFWERK) => {
            format!("{laufwerk}{}", &roh[SYSTEMLAUFWERK.len()..])
        }
        _ => {
            if self::laufwerk(roh)? != laufwerk {
                return Err(Fehler::Form);
            }
            roh.to_owned()
        }
    };
    if pfad.contains('%') || pfad.ends_with('\\') || !crate::windows_pfad(&pfad) {
        return Err(Fehler::Form);
    }
    Ok(pfad)
}

/// The length of a volume name `Volume{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}`.
const VOLUME_LAENGE: usize = 6 + 2 + 36;

/// The volume of the final path `endgueltig` of an open handle as `GetFinalPathNameByHandleW` gives it with `VOLUME_NAME_GUID`:
/// the part `Volume{<GUID>}` after the prefix `\\?\`, when a backslash or the end follows it. The mount manager of this machine
/// gives this name, not the medium.
///
/// # Errors
/// [`Fehler::Form`] for every other form.
pub(crate) fn volume(endgueltig: &str) -> Result<&str, Fehler> {
    let rest = endgueltig.strip_prefix(r"\\?\").ok_or(Fehler::Form)?;
    let name = rest.get(..VOLUME_LAENGE).ok_or(Fehler::Form)?;
    let nach = &rest[VOLUME_LAENGE..];
    let guid = name
        .strip_prefix("Volume{")
        .and_then(|g| g.strip_suffix('}'))
        .ok_or(Fehler::Form)?;
    let teile: Vec<&str> = guid.split('-').collect();
    let laengen: Vec<usize> = teile.iter().copied().map(str::len).collect();
    let hex = teile
        .iter()
        .all(|t| t.chars().all(|c| c.is_ascii_hexdigit()));
    if laengen != [8, 4, 4, 4, 12] || !hex || !(nach.is_empty() || nach.starts_with('\\')) {
        return Err(Fehler::Form);
    }
    Ok(name)
}

/// Whether the final path `endgueltig` of an open handle lies on the volume `windows` of the Windows folder (both by [`volume`],
/// the GUID without regard to ASCII case).
///
/// # Errors
/// [`Fehler::Form`] when either path has no volume name; [`Fehler::Volume`] for another volume.
pub(crate) fn gleiches_volume(endgueltig: &str, windows: &str) -> Result<(), Fehler> {
    if volume(endgueltig)?.eq_ignore_ascii_case(volume(windows)?) {
        Ok(())
    } else {
        Err(Fehler::Volume)
    }
}

/// The first target in a list of targets as `QueryDosDeviceW` writes it for one name: each target ends with a NUL, the newest
/// first. The newest target is the one the logon session resolves. Gives the text up to the first NUL.
///
/// # Errors
/// [`Fehler::Form`] for an empty list, an empty first target or a target that is no valid UTF-16.
pub(crate) fn erstes_ziel(liste: &[u16]) -> Result<String, Fehler> {
    let ende = liste.iter().position(|&z| z == 0).unwrap_or(liste.len());
    if ende == 0 {
        return Err(Fehler::Form);
    }
    String::from_utf16(&liste[..ende]).map_err(|_| Fehler::Form)
}

/// Whether the logon session has an own target for a drive: `sitzung`, the target of the drive as the session resolves it
/// ([`erstes_ziel`] of `QueryDosDeviceW`), differs from `global`, the target of the link of the same name in the global DOS
/// devices. Without an own target the session resolves the global link itself and reads the same text. So the texts are
/// compared as they are, and every difference counts as an own target, a difference of case too (fail closed).
///
/// # Errors
/// [`Fehler::Form`] when either text is empty.
pub(crate) fn eigene_belegung(sitzung: &str, global: &str) -> Result<bool, Fehler> {
    if sitzung.is_empty() || global.is_empty() {
        return Err(Fehler::Form);
    }
    Ok(sitzung != global)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drive_comes_from_the_windows_folder() {
        assert_eq!(laufwerk(r"C:\Windows").as_deref(), Ok("C:"));
        assert_eq!(laufwerk(r"d:\WINDOWS").as_deref(), Ok("D:"));
        assert_eq!(laufwerk(r"C:\").as_deref(), Ok("C:"));
        for schlecht in [
            "",
            "C:",
            "C:Windows",
            r"\\server\freigabe\Windows",
            r"\\?\C:\Windows",
            r"Windows",
            r"1:\Windows",
            r"Ä:\Windows",
        ] {
            assert_eq!(laufwerk(schlecht), Err(Fehler::Form), "{schlecht}");
        }
    }

    /// The standard value of Windows and its spellings of the variable.
    #[test]
    fn only_the_system_drive_is_replaced() {
        assert_eq!(
            programmdaten_aus(r"%SystemDrive%\ProgramData", "C:").as_deref(),
            Ok(r"C:\ProgramData")
        );
        assert_eq!(
            programmdaten_aus(r"%SYSTEMDRIVE%\ProgramData", "D:").as_deref(),
            Ok(r"D:\ProgramData")
        );
        assert_eq!(
            programmdaten_aus(r"%systemdrive%\Daten\ProgramData", "C:").as_deref(),
            Ok(r"C:\Daten\ProgramData")
        );
    }

    /// A fixed path counts only on the drive of Windows.
    #[test]
    fn a_fixed_path_counts_only_on_the_drive_of_windows() {
        assert_eq!(
            programmdaten_aus(r"C:\ProgramData", "C:").as_deref(),
            Ok(r"C:\ProgramData")
        );
        assert_eq!(
            programmdaten_aus(r"c:\ProgramData", "C:").as_deref(),
            Ok(r"c:\ProgramData")
        );
        assert_eq!(
            programmdaten_aus(r"W:\ProgramData", "C:"),
            Err(Fehler::Form)
        );
        assert_eq!(
            programmdaten_aus(r"D:\ProgramData", "C:"),
            Err(Fehler::Form)
        );
    }

    /// Every other value ends fail closed: another variable, a second variable, empty, relative, a share, a device path, a
    /// closing backslash, `..`, a stream.
    #[test]
    fn every_other_value_ends_fail_closed() {
        for roh in [
            "",
            r"%SystemRoot%\..\ProgramData",
            r"%ALLUSERSPROFILE%",
            r"%ProgramData%",
            r"%USERPROFILE%\ProgramData",
            r"%SystemDrive%\%USERNAME%",
            r"%SystemDrive%%SystemDrive%\ProgramData",
            r"%SystemDrive%",
            r"%SystemDrive%\",
            r"%SystemDrive%ProgramData",
            r"%SystemDrive",
            r"SystemDrive%\ProgramData",
            r"ProgramData",
            r"\ProgramData",
            r"\\server\freigabe\ProgramData",
            r"\\?\C:\ProgramData",
            r"\\.\C:\ProgramData",
            r"C:\ProgramData\",
            r"C:\ProgramData\..\Users",
            r"%SystemDrive%\ProgramData\..\Users",
            r"C:\ProgramData:strom",
            r"C:ProgramData",
        ] {
            assert_eq!(programmdaten_aus(roh, "C:"), Err(Fehler::Form), "{roh}");
        }
    }

    /// A drive of Windows without the form of a drive refuses every value.
    #[test]
    fn a_drive_without_form_refuses() {
        for laufwerk in ["", "C", "CC:", r"\\server", "1:"] {
            assert_eq!(
                programmdaten_aus(r"%SystemDrive%\ProgramData", laufwerk),
                Err(Fehler::Form),
                "{laufwerk}"
            );
        }
    }

    const C: &str = r"\\?\Volume{0a1b2c3d-0000-1111-2222-333344445555}\";
    const W: &str = r"\\?\Volume{9f8e7d6c-0000-1111-2222-333344445555}\ProgramData";

    #[test]
    fn the_volume_name_has_its_form() {
        assert_eq!(
            volume(C),
            Ok("Volume{0a1b2c3d-0000-1111-2222-333344445555}")
        );
        assert_eq!(
            volume(r"\\?\Volume{0A1B2C3D-0000-1111-2222-333344445555}"),
            Ok("Volume{0A1B2C3D-0000-1111-2222-333344445555}")
        );
        for schlecht in [
            "",
            r"C:\Windows",
            r"\\?\C:\Windows",
            r"\\?\UNC\server\freigabe",
            r"\\?\Volume{0a1b2c3d-0000-1111-2222-33334444555}\",
            r"\\?\Volume{0a1b2c3d-0000-1111-2222-3333444455555}\",
            r"\\?\Volume{0a1b2c3d-0000-1111-2222-33334444555x}\",
            r"\\?\Volume{0a1b2c3d00000-1111-2222-333344445555}\",
            r"\\?\Volume{0a1b2c3d-0000-1111-2222-333344445555}x",
            r"\\?\Volume(0a1b2c3d-0000-1111-2222-333344445555)\",
        ] {
            assert_eq!(volume(schlecht), Err(Fehler::Form), "{schlecht}");
        }
    }

    #[test]
    fn another_volume_is_refused() {
        // the GUID in upper case is the same volume; the word `Volume` has the one spelling of the system
        let c_daten =
            r"\\?\Volume{0A1B2C3D-0000-1111-2222-333344445555}\ProgramData\agent-workbench";
        assert_eq!(gleiches_volume(c_daten, C), Ok(()));
        assert_eq!(
            gleiches_volume(
                r"\\?\VOLUME{0a1b2c3d-0000-1111-2222-333344445555}\ProgramData",
                C
            ),
            Err(Fehler::Form)
        );
        assert_eq!(gleiches_volume(C, C), Ok(()));
        assert_eq!(gleiches_volume(W, C), Err(Fehler::Volume));
        assert_eq!(gleiches_volume(r"\\?\W:\ProgramData", C), Err(Fehler::Form));
        assert_eq!(gleiches_volume(W, r"C:\Windows"), Err(Fehler::Form));
    }

    fn breit(t: &str) -> Vec<u16> {
        t.encode_utf16().collect()
    }

    /// The newest target stands first; the list ends with two NUL, a buffer of the system may hold more after them.
    #[test]
    fn the_first_target_is_the_one_of_the_session() {
        let mut liste = breit(r"\??\X:\");
        liste.push(0);
        liste.extend(breit(r"\Device\HarddiskVolume3"));
        liste.extend([0, 0, 7, 7]);
        assert_eq!(erstes_ziel(&liste).as_deref(), Ok(r"\??\X:\"));
        let mut einer = breit(r"\Device\HarddiskVolume3");
        einer.extend([0, 0]);
        assert_eq!(
            erstes_ziel(&einer).as_deref(),
            Ok(r"\Device\HarddiskVolume3")
        );
        // without a NUL the whole buffer is the target
        assert_eq!(erstes_ziel(&breit("C")).as_deref(), Ok("C"));
        for schlecht in [vec![], vec![0], vec![0, 0], vec![0xD800, 0]] {
            assert_eq!(erstes_ziel(&schlecht), Err(Fehler::Form), "{schlecht:?}");
        }
    }

    /// The same text is no own target; another target, a target of DOS form and a difference of case are; an empty text is no
    /// answer.
    #[test]
    fn an_own_target_is_every_other_text() {
        let global = r"\Device\HarddiskVolume3";
        assert_eq!(eigene_belegung(global, global), Ok(false));
        for sitzung in [
            r"\??\X:\",
            r"\Device\HarddiskVolume3\umweg",
            r"\Device\HarddiskVolume4",
            r"\device\harddiskvolume3",
            r"\Device\HarddiskVolume3\",
        ] {
            assert_eq!(eigene_belegung(sitzung, global), Ok(true), "{sitzung}");
        }
        assert_eq!(eigene_belegung("", global), Err(Fehler::Form));
        assert_eq!(eigene_belegung(global, ""), Err(Fehler::Form));
    }
}

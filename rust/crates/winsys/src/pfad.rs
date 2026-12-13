//! Paths without the system: the form of a Windows path, the comparison "not redirected" of a given path with the canonical
//! path of its open handle, and the address of an `AF_UNIX` socket.

use crate::Fehler;

/// The length of `sun_path` in `sockaddr_un` of Windows (`afunix.h`), with the closing NUL.
pub(crate) const SUN_PATH: usize = 108;

/// Whether `pfad` is a Windows path of the contract: the one rule of the crate `winpfad` ([`winpfad::ist_windows_pfad`]),
/// with the device names `COM¹` to `COM³` and `LPT¹` to `LPT³` and without the drive root `C:\` alone. A work folder, a
/// program folder and a socket path need this form.
#[must_use]
pub fn windows_pfad(pfad: &str) -> bool {
    winpfad::ist_windows_pfad(pfad)
}

/// Whether `pfad` is a Windows path ([`windows_pfad`]) or a drive root alone ([`winpfad::ist_laufwerkswurzel`]). Only the
/// calls that open a folder by its path, check it or take its final path ask for this: the grants go to every parent of a
/// work folder down to the drive root, so the root is opened and checked too. Whether a root is allowed as a work or program
/// folder is the business of the caller, and none allows it.
pub(crate) fn pfad_oder_wurzel(pfad: &str) -> bool {
    windows_pfad(pfad) || winpfad::ist_laufwerkswurzel(pfad)
}

/// The text of `pfad` when it is UTF-8 and has the form of [`pfad_oder_wurzel`]. Every call that opens or makes an entry by its
/// path asks for it before the first system call, so that no alternate data stream (`datei:strom`), no UNC share and no device
/// path (`\\?\`, `\\.\`) is ever opened.
///
/// # Errors
/// [`Fehler::Form`] otherwise.
pub(crate) fn form(pfad: &std::path::Path) -> Result<&str, Fehler> {
    pfad.to_str()
        .filter(|t| pfad_oder_wurzel(t))
        .ok_or(Fehler::Form)
}

/// The directory of the global DOS devices in the namespace of the object manager. It lies in the root `\`, where only the
/// system and the administrators make objects; `\??` is the only name the object manager looks up in the DOS devices of the
/// logon session first, and this name is not `\??`.
pub(crate) const GLOBAL: &str = r"\GLOBAL??\";

/// The NT name of the path `pfad` in the global DOS devices: [`GLOBAL`] and the text of `pfad`, such as `\GLOBAL??\C:\Users`.
/// The path must have the form of [`pfad_oder_wurzel`]: absolute with a drive letter, no device path (`\\?\`, `\\.\`), no UNC
/// share, no stream, no `.` or `..`, no `/`. So the NT name names exactly the drive of the text and no other object; the
/// object manager takes the rest as written, without the rules of Win32 for dots, spaces or `/`, and the form leaves none of
/// them.
///
/// # Errors
/// [`Fehler::Form`] otherwise.
pub(crate) fn global_name(pfad: &std::path::Path) -> Result<String, Fehler> {
    Ok(format!("{GLOBAL}{}", form(pfad)?))
}

/// The final path `endgueltig` of an open handle, as `GetFinalPathNameByHandleW` gives it with
/// `FILE_NAME_NORMALIZED | VOLUME_NAME_DOS`, without its prefix `\\?\` and without any other change (the spelling on the
/// disk stays). The rest must have the form of [`pfad_oder_wurzel`]: so a UNC share (`\\?\UNC\…`), a volume without a drive
/// letter (`\\?\Volume{…}\…`) and every path without the prefix are refused.
///
/// # Errors
/// [`Fehler::Umgelenkt`] otherwise.
pub(crate) fn endpfad(endgueltig: &str) -> Result<&str, Fehler> {
    endgueltig
        .strip_prefix(r"\\?\")
        .filter(|ohne| pfad_oder_wurzel(ohne))
        .ok_or(Fehler::Umgelenkt)
}

/// The check "not redirected" (contract windows-einschluss, stage 13 of the inclusion file and step 6b): the final path
/// `endgueltig` of the open handle ([`endpfad`]) equals the given path `angegeben` by `gleich`. Under Windows `gleich` is
/// `CompareStringOrdinal` with `bIgnoreCase` TRUE, so the upper-case table of the system decides; this module holds no rule of
/// its own about case. A link, a junction or a mount point on the way gives another path; so does a short 8.3 name, because
/// the normalized path holds the long names.
///
/// # Errors
/// [`Fehler::Form`] when `angegeben` has not the form of [`pfad_oder_wurzel`]; [`Fehler::Umgelenkt`] when the final path has not
/// the form of [`endpfad`] or `gleich` says no.
pub(crate) fn nicht_umgelenkt(
    angegeben: &str,
    endgueltig: &str,
    gleich: impl FnOnce(&str, &str) -> bool,
) -> Result<(), Fehler> {
    if !pfad_oder_wurzel(angegeben) {
        return Err(Fehler::Form);
    }
    if gleich(angegeben, endpfad(endgueltig)?) {
        Ok(())
    } else {
        Err(Fehler::Umgelenkt)
    }
}

/// Whether `name` is the name of a local named pipe: `\\.\pipe\` and a rest of 1 to 256 characters without a NUL (the limit of
/// `CreateNamedPipeW`). A path to a file, a UNC pipe on another machine and every other device are no pipe name.
pub(crate) fn pipe_name_gut(name: &str) -> bool {
    name.strip_prefix(r"\\.\pipe\")
        .is_some_and(|r| !r.is_empty() && r.chars().count() <= 256 && !r.contains('\0'))
}

/// The checks of an `AF_UNIX` socket path before any system call: the bytes of `sun_path` ([`sun_path`]), the form of
/// [`windows_pfad`] and the parent folder, which the client then checks as an own folder that is not redirected. The
/// parent of `C:\m.sock` is the drive root `C:\`.
///
/// # Errors
/// [`Fehler::Form`] for a path that does not fit `sun_path`, has not the form, or is a drive root.
pub(crate) fn socket_pruefen(pfad: &str) -> Result<([u8; SUN_PATH], &str), Fehler> {
    let adresse = sun_path(pfad)?;
    if !windows_pfad(pfad) {
        return Err(Fehler::Form);
    }
    // the form has a drive, a colon, a backslash and a segment, so the last backslash stands at 2 or later
    match pfad.rfind('\\') {
        Some(2) => Ok((adresse, &pfad[..3])),
        Some(i) => Ok((adresse, &pfad[..i])),
        None => Err(Fehler::Form),
    }
}

/// The bytes of `sun_path` for the path `pfad`: its UTF-8 bytes and a NUL, padded with NUL to [`SUN_PATH`] bytes.
///
/// # Errors
/// [`Fehler::Form`] when the path holds a NUL or does not fit with its NUL.
pub(crate) fn sun_path(pfad: &str) -> Result<[u8; SUN_PATH], Fehler> {
    let b = pfad.as_bytes();
    if b.is_empty() || b.len() >= SUN_PATH || b.contains(&0) {
        return Err(Fehler::Form);
    }
    let mut aus = [0_u8; SUN_PATH];
    aus[..b.len()].copy_from_slice(b);
    Ok(aus)
}

/// The most UTF-16 units of one name on NTFS.
pub(crate) const GLIED_MAX: usize = 255;

/// Whether `name` is one segment of a Windows path: no `\`, at most [`GLIED_MAX`] UTF-16 units, and below a drive it gives a path
/// of the form of [`windows_pfad`]. So it is not empty, not `.` or `..`, holds no `/`, no `:` (no alternate data stream), no
/// NUL or other control character and no wildcard, and is no device name.
pub(crate) fn glied_gut(name: &str) -> bool {
    !name.contains('\\')
        && name.encode_utf16().count() <= GLIED_MAX
        && windows_pfad(&format!(r"C:\{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One segment passes; an empty one, a dot segment, a separator, a stream and a device name do not.
    #[test]
    fn ein_glied_ist_ein_name_ohne_trenner() {
        let lang = "a".repeat(GLIED_MAX);
        for gut in ["s-1", "s-12", "gespraeche", "x.json", lang.as_str()] {
            assert!(glied_gut(gut), "{gut}");
        }
        let zu_lang = "a".repeat(GLIED_MAX + 1);
        for schlecht in [
            "",
            ".",
            "..",
            r"a\b",
            "a/b",
            "a:b",
            "a::$DATA",
            "a\u{0}b",
            "a*",
            "NUL",
            "con",
            "a\u{1}",
            zu_lang.as_str(),
        ] {
            assert!(!glied_gut(schlecht), "{schlecht:?}");
        }
    }

    /// Paths of the form, and paths without it.
    #[test]
    fn form_der_windows_pfade() {
        for gut in [
            r"c:\x",
            r"C:\Users\beispiel\Projekte",
            r"Z:\a b\c.d\e",
            r"C:\Users\beispiel\Ärger\ß",
            r"C:\CONSOLE",
            r"C:\COM10",
            r"C:\LPT",
            r"C:\x.CON",
            r"C:\.git",
            "C:\\a\u{A0}b",
        ] {
            assert!(windows_pfad(gut), "{gut}");
        }
        let lang = format!(r"C:\{}", "a".repeat(winpfad::PFAD_MAX - 3));
        assert!(windows_pfad(&lang));
        let zu_lang = format!(r"C:\{}", "a".repeat(winpfad::PFAD_MAX - 2));
        assert!(!windows_pfad(&zu_lang));
        for schlecht in [
            "",
            "C:",
            r"C:x",
            r"C:/x",
            r"1:\x",
            r"\\server\share\x",
            r"\\?\C:\x",
            r"\\.\pipe\x",
            r"C:\x\",
            r"C:\\x",
            r"C:\x\\y",
            r"C:\x\.",
            r"C:\x\..",
            r"C:\x.",
            r"C:\x ",
            r"C:\a<b",
            r"C:\a>b",
            r"C:\a:b",
            r#"C:\a"b"#,
            r"C:\a/b",
            r"C:\a|b",
            r"C:\a?b",
            r"C:\a*b",
            "C:\\a\u{1}b",
            "C:\\a\u{1F}b",
            "C:\\a\u{7F}b",
            "C:\\a\u{80}b",
            "C:\\a\u{9F}b",
            "C:\\a\0b",
            r"C:\CON",
            r"C:\con",
            r"C:\Nul.txt",
            r"C:\x\aux.tar.gz",
            r"C:\PRN",
            r"C:\COM0",
            r"C:\com9",
            r"C:\LPT1",
            r"C:\lpt5.log",
            r"C:\COM¹",
            r"C:\LPT³.txt",
            r"C:\NUL .txt",
            r"C:\",
            r"z:\",
        ] {
            assert!(!windows_pfad(schlecht), "{schlecht:?}");
        }
    }

    /// The drive root alone is no Windows path, but a folder that the calls by path open (the parents of a work folder).
    #[test]
    fn wurzel_nur_fuer_die_aufrufe_mit_pfad() {
        for wurzel in [r"C:\", r"z:\"] {
            assert!(pfad_oder_wurzel(wurzel), "{wurzel}");
        }
        assert!(pfad_oder_wurzel(r"C:\x\y"));
        for schlecht in [
            "",
            "C:",
            r"C:\\",
            r"1:\",
            "C:/",
            r"C:\x\",
            r"\\?\C:\",
            r"C:\COM¹",
        ] {
            assert!(!pfad_oder_wurzel(schlecht), "{schlecht:?}");
        }
        assert_eq!(form(std::path::Path::new(r"C:\")), Ok(r"C:\"));
        assert_eq!(form(std::path::Path::new(r"C:\a\LPT²")), Err(Fehler::Form));
    }

    /// The NT name in the global DOS devices: the text of the path behind `\GLOBAL??\`, a drive root too. Every path without the
    /// form gives no name: relative, without a drive, a device path, a UNC share, a stream, `.` or `..`, `/`, a dot or a space at
    /// the end, a device name, a control character.
    #[test]
    fn globaler_name_nur_fuer_die_form() {
        let name = |p: &str| global_name(std::path::Path::new(p));
        assert_eq!(
            name(r"C:\heim\beispiel").as_deref(),
            Ok(r"\GLOBAL??\C:\heim\beispiel")
        );
        assert_eq!(
            name(r"c:\Program Files").as_deref(),
            Ok(r"\GLOBAL??\c:\Program Files")
        );
        assert_eq!(name(r"C:\").as_deref(), Ok(r"\GLOBAL??\C:\"));
        for schlecht in [
            "",
            "heim",
            r"heim\beispiel",
            r"\heim\beispiel",
            "C:",
            "C:heim",
            r"\\?\C:\heim",
            r"\\.\C:\heim",
            r"\??\C:\heim",
            r"\GLOBAL??\C:\heim",
            r"\\server\freigabe\heim",
            r"\\?\UNC\server\freigabe",
            r"C:\heim:strom",
            r"C:\heim\..\Windows",
            r"C:\heim\.",
            r"C:\heim/beispiel",
            "C:/heim",
            r"C:\heim\beispiel.",
            r"C:\heim\beispiel ",
            r"C:\heim\NUL",
            "C:\\heim\u{1}",
            r"C:\heim\",
            r"1:\heim",
        ] {
            assert_eq!(name(schlecht), Err(Fehler::Form), "{schlecht:?}");
        }
    }

    /// A stand-in for `CompareStringOrdinal` in the pure tests: ASCII case only. Under Windows the system decides.
    fn ascii(a: &str, b: &str) -> bool {
        a.eq_ignore_ascii_case(b)
    }

    /// The final path loses its prefix and nothing else: the spelling on the disk stays. UNC, volume paths, other device paths
    /// and paths without the prefix are refused.
    #[test]
    fn endpfad_nur_ohne_praefix() {
        assert_eq!(
            endpfad(r"\\?\C:\Users\beispiel\Straße"),
            Ok(r"C:\Users\beispiel\Straße")
        );
        assert_eq!(endpfad(r"\\?\c:\USERS\K"), Ok(r"c:\USERS\K"));
        assert_eq!(endpfad("\\\\?\\C:\\a\\\u{212A}"), Ok("C:\\a\\\u{212A}"));
        assert_eq!(endpfad(r"\\?\C:\"), Ok(r"C:\"));
        for falsch in [
            r"C:\Users\beispiel",
            r"\\?\UNC\server\share\a",
            r"\\?\UNC\localhost\C$\a",
            r"\\?\Volume{12345678-1234-1234-1234-123456789abc}\a",
            r"\\?\GLOBALROOT\Device\HarddiskVolume3\a",
            r"\\.\C:\a",
            r"\\?\\?\C:\a",
            r"\\?\C:\a\",
            r"\\?\C:\a:strom",
            r"\\server\share\a",
            r"\??\C:\a",
            "",
        ] {
            assert_eq!(endpfad(falsch), Err(Fehler::Umgelenkt), "{falsch}");
        }
    }

    /// `gleich` gets the given path and the final path without its prefix, both unchanged, and decides alone; the form rules
    /// refuse before it is asked.
    #[test]
    fn nicht_umgelenkt_fragt_den_vergleich() {
        let p = r"C:\Users\beispiel\Projekte\a";
        let mut gesehen = None;
        assert_eq!(
            nicht_umgelenkt(p, r"\\?\c:\USERS\Beispiel\projekte\A", |a, b| {
                gesehen = Some((a.to_owned(), b.to_owned()));
                true
            }),
            Ok(())
        );
        assert_eq!(
            gesehen,
            Some((p.to_owned(), r"c:\USERS\Beispiel\projekte\A".to_owned()))
        );
        assert_eq!(
            nicht_umgelenkt(p, r"\\?\C:\Users\beispiel\Projekte\a", |_, _| false),
            Err(Fehler::Umgelenkt),
            "the comparison decides, also for equal bytes"
        );
        assert_eq!(nicht_umgelenkt(r"C:\", r"\\?\C:\", ascii), Ok(()));
        assert_eq!(
            nicht_umgelenkt("C:\\Straße", "\\\\?\\C:\\Straße", ascii),
            Ok(())
        );
        for anders in [
            r"\\?\C:\Users\beispiel\Projekte\b",
            r"\\?\D:\Users\beispiel\Projekte\a",
            r"\\?\C:\Users\beispiel\Projekte\a\b",
            r"\\?\C:\Users\beispiel\Projekte",
        ] {
            assert_eq!(
                nicht_umgelenkt(p, anders, ascii),
                Err(Fehler::Umgelenkt),
                "{anders}"
            );
        }
        // the form of the final path refuses whatever the comparison would say
        for anders in [
            r"C:\Users\beispiel\Projekte\a",
            r"\\?\UNC\server\share\a",
            r"\\?\Volume{12345678-1234-1234-1234-123456789abc}\a",
            r"\\?\C:\Users\beispiel\Projekte\a\",
            r"\\.\C:\Users\beispiel\Projekte\a",
            "",
        ] {
            assert_eq!(
                nicht_umgelenkt(p, anders, |_, _| true),
                Err(Fehler::Umgelenkt),
                "{anders}"
            );
        }
        assert_eq!(
            nicht_umgelenkt(
                r"C:\Users\BEISPI~1\a",
                r"\\?\C:\Users\beispiel-lang\a",
                ascii
            ),
            Err(Fehler::Umgelenkt),
            "a short 8.3 name differs from the long name"
        );
        assert_eq!(
            nicht_umgelenkt(r"C:\x\", r"\\?\C:\x\", |_, _| true),
            Err(Fehler::Form)
        );
        assert_eq!(
            nicht_umgelenkt(r"\\?\C:\x", r"\\?\C:\x", |_, _| true),
            Err(Fehler::Form)
        );
    }

    /// W3, before any system call: the address, the form and the parent folder of a socket path.
    #[test]
    fn socket_pfad_und_elternordner() {
        let (a, eltern) = socket_pruefen(r"C:\Users\beispiel\lauf\m.sock").expect("form");
        assert_eq!(eltern, r"C:\Users\beispiel\lauf");
        assert_eq!(&a[..29], br"C:\Users\beispiel\lauf\m.sock");
        assert_eq!(socket_pruefen(r"C:\m.sock").map(|(_, e)| e), Ok(r"C:\"));
        assert_eq!(socket_pruefen(r"D:\a\b").map(|(_, e)| e), Ok(r"D:\a"));
        for falsch in [
            r"C:\",
            r"m.sock",
            r"\\server\share\m.sock",
            r"\\?\C:\lauf\m.sock",
            r"C:\lauf\m.sock:strom",
            r"C:\lauf\m.sock\",
            r"C:\lauf\NUL",
            "",
        ] {
            assert_eq!(socket_pruefen(falsch).err(), Some(Fehler::Form), "{falsch}");
        }
        let lang = format!(r"C:\{}", "a".repeat(SUN_PATH - 3));
        assert_eq!(
            socket_pruefen(&lang).err(),
            Some(Fehler::Form),
            "does not fit sun_path"
        );
    }

    /// Only a local pipe name passes.
    #[test]
    fn pipe_namen() {
        assert!(pipe_name_gut(r"\\.\pipe\wb-plattform"));
        assert!(pipe_name_gut(&format!(r"\\.\pipe\{}", "a".repeat(256))));
        for n in [
            String::new(),
            r"\\.\pipe\".to_owned(),
            format!(r"\\.\pipe\{}", "a".repeat(257)),
            "\\\\.\\pipe\\a\0b".to_owned(),
            r"\\server\pipe\wb-plattform".to_owned(),
            r"\\.\PhysicalDrive0".to_owned(),
            r"C:\pipe\x".to_owned(),
            r"\\?\pipe\x".to_owned(),
        ] {
            assert!(!pipe_name_gut(&n), "{n:?}");
        }
    }

    /// The address holds the bytes and NULs; a path with a NUL, an empty path or one of 108 bytes or more is refused.
    #[test]
    fn adresse_des_sockets() {
        let a = sun_path(r"C:\x\m.sock").expect("fits");
        assert_eq!(&a[..11], br"C:\x\m.sock");
        assert!(a[11..].iter().all(|b| *b == 0));
        let grenze = "a".repeat(SUN_PATH - 1);
        assert_eq!(sun_path(&grenze).map(|a| a[SUN_PATH - 1]), Ok(0));
        assert_eq!(sun_path(&"a".repeat(SUN_PATH)), Err(Fehler::Form));
        assert_eq!(sun_path("a\0b"), Err(Fehler::Form));
        assert_eq!(sun_path(""), Err(Fehler::Form));
    }
}

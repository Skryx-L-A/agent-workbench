//! The folder key and the name of the app container of a project (contract windows-einschluss, section Begriffe), without the
//! system.

use formate::kette::sha256_hex;

use crate::Fehler;
use crate::pfad::windows_pfad;
use crate::sid::Sid;

/// The folder key of the work folder with the final path `endpfad` (contract windows-einschluss, section Begriffe, and
/// `fallregel.txt`): SHA-256 over the UTF-16LE bytes of the path exactly as it is, as 64 lower-case hex digits. No case is
/// changed: the path is the final path of the handle of the work folder (`GetFinalPathNameByHandleW` with
/// `FILE_NAME_NORMALIZED | VOLUME_NAME_DOS`, without the prefix `\\?\`), so it holds the spelling on the disk, and two folders
/// that NTFS keeps apart (such as `k` and U+212A KELVIN SIGN) get two keys. [`crate::ordner_schluessel_von`] takes it from the
/// handle; the starter does so as the person before step 6d, never the agent in the container.
///
/// # Errors
/// [`Fehler::Form`] when `endpfad` has not the form of a Windows path ([`windows_pfad`]); the form has no drive root alone (no
/// work folder).
pub fn ordner_schluessel(endpfad: &str) -> Result<String, Fehler> {
    if !windows_pfad(endpfad) {
        return Err(Fehler::Form);
    }
    let bytes: Vec<u8> = endpfad.encode_utf16().flat_map(u16::to_le_bytes).collect();
    Ok(sha256_hex(&bytes))
}

/// The folder key from the final path `endgueltig` as the system gives it, with its prefix `\\?\` ([`crate::pfad::endpfad`]).
///
/// # Errors
/// [`Fehler::Umgelenkt`] for a final path without the prefix or with a UNC or volume form; the errors of [`ordner_schluessel`].
pub(crate) fn schluessel_aus_endpfad(endgueltig: &str) -> Result<String, Fehler> {
    ordner_schluessel(crate::pfad::endpfad(endgueltig)?)
}

/// Whether `s` is a folder key: 64 lower-case hex digits.
pub(crate) fn schluessel_gut(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `name` is the name of an app container of this contract: `wb.` and 32 lower-case hex digits, 35 characters.
pub(crate) fn name_gut(name: &str) -> bool {
    name.len() == 35
        && name.starts_with("wb.")
        && name[3..]
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The name of the app container of the person `nutzer` and the project with the folder key `schluessel`: `wb.` and the first 32 hex
/// digits of SHA-256 over `<user SID>` LF `<folder key>`, as UTF-8; 35 characters.
///
/// # Errors
/// [`Fehler::Form`] when `schluessel` is no folder key or `nutzer` is a package SID (a person is never an app package).
pub fn appcontainer_name(nutzer: &Sid, schluessel: &str) -> Result<String, Fehler> {
    // authority 15 (`APPLICATION PACKAGE AUTHORITY`) holds every package SID, the app containers among them
    if !schluessel_gut(schluessel) || nutzer.autoritaet() == 15 {
        return Err(Fehler::Form);
    }
    let text = format!("{}\n{schluessel}", nutzer.text());
    let hash = sha256_hex(text.as_bytes());
    Ok(format!("wb.{}", &hash[..32]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixed values: the key is the hash of the path as UTF-16LE without any change of case; the name the first 32 digits of the
    /// hash of SID LF key. The hex values are computed outside the crate (Python hashlib over `str.encode("utf-16-le")`).
    #[test]
    fn feste_werte() {
        let k = ordner_schluessel(r"C:\Users\beispiel\Projekte\A").expect("form");
        assert_eq!(
            k,
            sha256_hex(&[
                b'C', 0, b':', 0, b'\\', 0, b'U', 0, b's', 0, b'e', 0, b'r', 0, b's', 0, b'\\', 0,
                b'b', 0, b'e', 0, b'i', 0, b's', 0, b'p', 0, b'i', 0, b'e', 0, b'l', 0, b'\\', 0,
                b'P', 0, b'r', 0, b'o', 0, b'j', 0, b'e', 0, b'k', 0, b't', 0, b'e', 0, b'\\', 0,
                b'A', 0,
            ])
        );
        assert_eq!(
            k,
            "4e8ae71556b97434dffe723f242054a7f200bf6ea72a8aac50191d43aa501f01"
        );
        assert!(schluessel_gut(&k));
        // another spelling is another key: the key never changes case
        assert_eq!(
            ordner_schluessel(r"C:\Users\beispiel\Projekte\a"),
            Ok("f58a47cb0d6b9e856630f86dbb40f0c735d8e574b531448274b7d1f44c15ce8b".to_owned())
        );
        assert_eq!(
            ordner_schluessel(r"C:\Ä"),
            Ok("fc2c8b196ad6cc498b3da76b19ea7fd73f0bdb3f8442136b1a6c59828c7294a6".to_owned())
        );
        assert_eq!(
            ordner_schluessel(r"C:\Ä"),
            Ok(sha256_hex(b"C\0:\0\\\0\xC4\0"))
        );
        assert_eq!(
            ordner_schluessel(r"C:\ä"),
            Ok("9e49eb5aa04e9423815233cef4e6dbbb853be60e4a600c9450e6088fe9909dcd".to_owned())
        );
        assert_ne!(
            ordner_schluessel("C:\\a\\k"),
            ordner_schluessel("C:\\a\\\u{212A}")
        );
        let nutzer = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form");
        let name = appcontainer_name(&nutzer, &k).expect("name");
        let erwartet = sha256_hex(format!("S-1-5-21-1-2-3-1001\n{k}").as_bytes());
        assert_eq!(name, format!("wb.{}", &erwartet[..32]));
        assert_eq!(name, "wb.2848f80b8ea863257932467d5265ec3b");
        assert_eq!(name.len(), 35);
        assert!(name_gut(&name));
        let projekt_b = ordner_schluessel(r"C:\Users\beispiel\Projekte\B").expect("form");
        assert_ne!(
            appcontainer_name(&nutzer, &projekt_b),
            Ok(name.clone()),
            "another project, another name"
        );
        let anderer = Sid::aus_text("S-1-5-21-1-2-3-1002").expect("form");
        assert_ne!(
            appcontainer_name(&anderer, &k),
            Ok(name),
            "another person, another name (W11)"
        );
    }

    /// Paths without the form and the drive root have no key; the final path loses only its prefix.
    #[test]
    fn ohne_form_kein_schluessel() {
        assert_eq!(ordner_schluessel(""), Err(Fehler::Form));
        assert_eq!(ordner_schluessel(r"C:\"), Err(Fehler::Form));
        assert_eq!(ordner_schluessel(r"\\?\C:\x"), Err(Fehler::Form));
        assert_eq!(ordner_schluessel(r"C:\x\"), Err(Fehler::Form));
        assert!(ordner_schluessel(r"C:\x").is_ok());
        assert_eq!(
            schluessel_aus_endpfad(r"\\?\C:\Users\beispiel\Projekte\A"),
            ordner_schluessel(r"C:\Users\beispiel\Projekte\A")
        );
        assert_eq!(
            schluessel_aus_endpfad(r"C:\Users\beispiel\Projekte\A"),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(
            schluessel_aus_endpfad(r"\\?\UNC\server\share\a"),
            Err(Fehler::Umgelenkt)
        );
        assert_eq!(schluessel_aus_endpfad(r"\\?\C:\"), Err(Fehler::Form));
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// The test vector of the contract (`rust/spec/windows-einschluss/fallregel.txt`): each line with a key gives exactly that
    /// key; each refused line has no key and no path form, the drive root `C:\` included (the calls by path still open it as a
    /// parent of a work folder, `pfad::pfad_oder_wurzel`).
    #[test]
    fn testvektor_des_vertrags() {
        const VEKTOR: &str = include_str!("../../../spec/windows-einschluss/fallregel.txt");
        let (mut mit, mut ohne) = (0, 0);
        for (nr, zeile) in VEKTOR.lines().enumerate() {
            let pfad = json_feld(zeile, "pfad").unwrap_or_else(|| panic!("line {}: pfad", nr + 1));
            if let Some(schluessel) = json_feld(zeile, "schluessel") {
                assert_eq!(
                    ordner_schluessel(&pfad),
                    Ok(schluessel),
                    "line {}: {pfad:?}",
                    nr + 1
                );
                mit += 1;
            } else {
                assert_eq!(
                    json_feld(zeile, "erwartet").as_deref(),
                    Some("abgelehnt"),
                    "line {}",
                    nr + 1
                );
                assert_eq!(
                    ordner_schluessel(&pfad),
                    Err(Fehler::Form),
                    "line {}: {pfad:?}",
                    nr + 1
                );
                assert!(!windows_pfad(&pfad), "line {}: {pfad:?}", nr + 1);
                ohne += 1;
            }
        }
        assert_eq!((mit, ohne), (22, 16), "the lines of the vector");
    }

    /// The string value of the key `feld` of one JSON line of the vector (flat object, string values). Escapes: `\\`, `\"`,
    /// `\/`, `\n`, `\t`, `\uXXXX` with surrogate pairs. Only for the test vector; no general JSON reader.
    fn json_feld(zeile: &str, feld: &str) -> Option<String> {
        let rest = &zeile[zeile.find(&format!("\"{feld}\":"))? + feld.len() + 3..];
        let mut z = rest.trim_start().strip_prefix('"')?.chars();
        let mut aus = String::new();
        let mut einheiten: Vec<u16> = Vec::new();
        loop {
            let c = z.next()?;
            if c == '\\' {
                let e = z.next()?;
                if e == 'u' {
                    let hex: String = z.by_ref().take(4).collect();
                    einheiten.push(u16::from_str_radix(&hex, 16).ok()?);
                    continue;
                }
                aus.push_str(&String::from_utf16(&std::mem::take(&mut einheiten)).ok()?);
                aus.push(match e {
                    '\\' => '\\',
                    '"' => '"',
                    '/' => '/',
                    'n' => '\n',
                    't' => '\t',
                    _ => return None,
                });
                continue;
            }
            aus.push_str(&String::from_utf16(&std::mem::take(&mut einheiten)).ok()?);
            if c == '"' {
                return Some(aus);
            }
            aus.push(c);
        }
    }

    /// The small reader of the vector: escapes and surrogate pairs.
    #[test]
    fn json_feld_liest_den_vektor() {
        let z = r#"{"pfad": "C:\\a\\\u212a\ud83d\ude00\"x", "erwartet": "abgelehnt"}"#;
        assert_eq!(
            json_feld(z, "pfad").as_deref(),
            Some("C:\\a\\\u{212A}\u{1F600}\"x")
        );
        assert_eq!(json_feld(z, "erwartet").as_deref(), Some("abgelehnt"));
        assert_eq!(json_feld(z, "schluessel"), None);
        assert_eq!(
            json_feld(r#"{"pfad": "\ud801"}"#, "pfad"),
            None,
            "a lone surrogate"
        );
    }

    /// Wrong keys, a person that is an app package, and wrong names are refused.
    #[test]
    fn falsche_formen() {
        let nutzer = Sid::aus_text("S-1-5-21-1-2-3-1001").expect("form");
        let gut = "a".repeat(64);
        assert!(appcontainer_name(&nutzer, &gut).is_ok());
        for k in [
            "a".repeat(63),
            "a".repeat(65),
            "A".repeat(64),
            "g".repeat(64),
            format!("{}-", "a".repeat(63)),
        ] {
            assert_eq!(appcontainer_name(&nutzer, &k), Err(Fehler::Form), "{k}");
            assert!(!schluessel_gut(&k));
        }
        let paket = Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("form");
        assert_eq!(appcontainer_name(&paket, &gut), Err(Fehler::Form));
        let alle = Sid::aus_text("S-1-15-2-1").expect("form");
        assert_eq!(appcontainer_name(&alle, &gut), Err(Fehler::Form));
        assert!(schluessel_gut(&format!("{}0123456789", "f".repeat(54))));
        for n in [
            "wb.0123456789abcdef0123456789abcdef",
            "wb.ffffffffffffffffffffffffffffffff",
        ] {
            assert!(name_gut(n), "{n}");
        }
        for n in [
            "",
            "wb.",
            "wb.0123456789abcdef0123456789abcde",
            "wb.0123456789abcdef0123456789abcdef0",
            "wb.0123456789ABCDEF0123456789abcdef",
            "xb.0123456789abcdef0123456789abcdef",
            "wb-0123456789abcdef0123456789abcdef",
            "wb.0123456789abcdef0123456789abcdeg",
        ] {
            assert!(!name_gut(n), "{n}");
        }
    }
}

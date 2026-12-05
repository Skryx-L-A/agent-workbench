//! The pure decisions of part D (the sign-in under Windows, contract 9, section 3d): which entry of a tree is descended into
//! before it is deleted, and whether a process counts as living. The system calls stand in `sys`.

use crate::liste::{ATTR_ORDNER, ATTR_UMLENKUNG};

/// The exit code `STILL_ACTIVE` (259) that `GetExitCodeProcess` gives for a process that still runs.
pub(crate) const NOCH_AKTIV: u32 = 259;

/// `ERROR_ACCESS_DENIED`.
const ZUGRIFF_VERWEIGERT: u32 = 5;
/// `ERROR_INVALID_PARAMETER`: `OpenProcess` gives it for a process id that names no process.
const UNGUELTIGER_PARAMETER: u32 = 87;

/// What the delete of a tree does with one entry, from its attributes (`FILE_ATTRIBUTE_TAG_INFO`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Eintrag {
    /// A folder that is no reparse point: its entries go first, then the folder itself.
    Absteigen,
    /// A file, or any reparse point (also one of a folder): it goes as itself, its target is never touched.
    Selbst,
}

/// The decision for one entry: only a folder without a reparse point is descended into.
pub(crate) fn eintrag(attribute: u32) -> Eintrag {
    if attribute & ATTR_ORDNER != 0 && attribute & ATTR_UMLENKUNG == 0 {
        Eintrag::Absteigen
    } else {
        Eintrag::Selbst
    }
}

/// Whether a process lives, from the result of opening it (`OpenProcess` with `PROCESS_QUERY_LIMITED_INFORMATION`) and reading
/// its exit code: `Ok(code)` is the code read, `Err(e)` the Win32 error of the open or the read. The same rule as under Unix
/// (contract 9, section 3a): a process that does not exist (`ERROR_INVALID_PARAMETER`) or may not be opened by the person
/// (`ERROR_ACCESS_DENIED`, it is not hers) is not living; a code other than `STILL_ACTIVE` is an ended process. Every other answer
/// is unclear: `None`, and the caller counts the process as living.
pub(crate) fn lebt_urteil(gelesen: Result<u32, u32>) -> Option<bool> {
    match gelesen {
        Ok(code) => Some(code == NOCH_AKTIV),
        Err(UNGUELTIGER_PARAMETER | ZUGRIFF_VERWEIGERT) => Some(false),
        Err(_) => None,
    }
}

/// The offset of `FileAttributes` in a record `FILE_FULL_DIR_INFO`.
const ATTRIBUTE_AB: usize = 56;
/// The offset of `FileNameLength` (in bytes).
const NAMENSLAENGE_AB: usize = 60;
/// The offset of `FileName` (UTF-16 without NUL).
const NAME_AB: usize = 68;

fn u32_bei(puffer: &[u8], ab: usize) -> Option<u32> {
    let bytes = puffer.get(ab..ab.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// The names of one buffer of `GetFileInformationByHandleEx` with `FileFullDirectoryInfo`, as a copy of `n` bytes: a chain of
/// records `FILE_FULL_DIR_INFO`, each with `NextEntryOffset` (0 for the last), `FileAttributes`, `FileNameLength` and the name in
/// UTF-16 behind. The names `.` and `..` are left out. A record that leaves the buffer, an offset that does not move forward, and a
/// name that is no valid UTF-16 make the whole buffer invalid (`None`): the delete then stops (fail closed).
pub(crate) fn namen_lesen(puffer: &[u8]) -> Option<Vec<(String, u32)>> {
    let mut namen = Vec::new();
    let mut ab = 0_usize;
    loop {
        let weiter = usize::try_from(u32_bei(puffer, ab)?).ok()?;
        let attribute = u32_bei(puffer, ab.checked_add(ATTRIBUTE_AB)?)?;
        let laenge = usize::try_from(u32_bei(puffer, ab.checked_add(NAMENSLAENGE_AB)?)?).ok()?;
        let von = ab.checked_add(NAME_AB)?;
        let roh = puffer.get(von..von.checked_add(laenge)?)?;
        let (paare, rest) = roh.as_chunks::<2>();
        if !rest.is_empty() {
            return None;
        }
        let einheiten: Vec<u16> = paare.iter().map(|c| u16::from_le_bytes(*c)).collect();
        let name = String::from_utf16(&einheiten).ok()?;
        if name != "." && name != ".." {
            namen.push((name, attribute));
        }
        if weiter == 0 {
            return Some(namen);
        }
        // a record is at least as long as its fixed part: an offset that points into it would read the same bytes again
        if weiter < NAME_AB {
            return None;
        }
        ab = ab.checked_add(weiter)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One record with the name `name`, the attributes and the offset to the next (0 for the last), padded to 8 bytes.
    fn satz(name: &str, attribute: u32, letzter: bool) -> Vec<u8> {
        let einheiten: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut s = vec![0_u8; NAME_AB];
        s[ATTRIBUTE_AB..ATTRIBUTE_AB + 4].copy_from_slice(&attribute.to_le_bytes());
        let n = u32::try_from(einheiten.len()).expect("short");
        s[NAMENSLAENGE_AB..NAMENSLAENGE_AB + 4].copy_from_slice(&n.to_le_bytes());
        s.extend_from_slice(&einheiten);
        while !s.len().is_multiple_of(8) {
            s.push(0);
        }
        let weiter = if letzter {
            0
        } else {
            u32::try_from(s.len()).expect("short")
        };
        s[0..4].copy_from_slice(&weiter.to_le_bytes());
        s
    }

    /// The chain of records gives every name with its attributes in order, without `.` and `..`.
    #[test]
    fn die_namen_einer_liste() {
        let mut p = satz(".", ATTR_ORDNER, false);
        p.extend(satz("..", ATTR_ORDNER, false));
        p.extend(satz("heim", ATTR_ORDNER, false));
        p.extend(satz("config.json", 0x20, false));
        p.extend(satz("äß", ATTR_UMLENKUNG, true));
        assert_eq!(
            namen_lesen(&p),
            Some(vec![
                ("heim".to_owned(), ATTR_ORDNER),
                ("config.json".to_owned(), 0x20),
                ("äß".to_owned(), ATTR_UMLENKUNG),
            ])
        );
        assert_eq!(namen_lesen(&satz("..", ATTR_ORDNER, true)), Some(vec![]));
        assert_eq!(
            namen_lesen(&satz("a.", 0, true)),
            Some(vec![("a.".to_owned(), 0)])
        );
    }

    /// A buffer that ends inside a record, a name longer than the buffer, an odd name length, broken UTF-16 and an offset that does
    /// not move past the fixed part are invalid as a whole.
    #[test]
    fn eine_kaputte_liste_ist_ungueltig() {
        assert_eq!(namen_lesen(&[]), None);
        let gut = satz("abc", 0, true);
        assert_eq!(namen_lesen(&gut[..NAME_AB + 2]), None);
        assert_eq!(namen_lesen(&gut[..NAME_AB - 1]), None);
        let mut lang = gut.clone();
        lang[NAMENSLAENGE_AB..NAMENSLAENGE_AB + 4].copy_from_slice(&200_u32.to_le_bytes());
        assert_eq!(namen_lesen(&lang), None);
        let mut ungerade = gut.clone();
        ungerade[NAMENSLAENGE_AB..NAMENSLAENGE_AB + 4].copy_from_slice(&5_u32.to_le_bytes());
        assert_eq!(namen_lesen(&ungerade), None);
        let mut kaputt = satz("ab", 0, true);
        kaputt[NAME_AB..NAME_AB + 2].copy_from_slice(&0xD800_u16.to_le_bytes());
        assert_eq!(namen_lesen(&kaputt), None);
        let mut kurz = satz("ab", 0, false);
        kurz[0..4].copy_from_slice(&8_u32.to_le_bytes());
        assert_eq!(namen_lesen(&kurz), None);
        let mut gerade_genug = satz("ab", 0, false);
        let feste = u32::try_from(NAME_AB).expect("short");
        gerade_genug[0..4].copy_from_slice(&feste.to_le_bytes());
        gerade_genug.extend(vec![0_u8; 8]);
        // the second record starts at 68 and has no room for its fixed part
        assert_eq!(namen_lesen(&gerade_genug), None);
        let mut zwei = satz("ab", 0, false);
        let erster = zwei.len();
        zwei.extend(satz("cd", 0x20, true));
        assert_eq!(
            namen_lesen(&zwei),
            Some(vec![("ab".to_owned(), 0), ("cd".to_owned(), 0x20)])
        );
        assert!(erster >= NAME_AB);
    }

    /// The offset to the next record is at least the fixed part: every smaller offset (it would read bytes of the same record
    /// again) is invalid, also in a buffer that is long enough to be read from there, and exactly the fixed part is valid when
    /// the record has no name and the next one follows at once.
    #[test]
    fn der_versatz_zum_naechsten_satz_hat_eine_untergrenze() {
        for weiter in 1..NAME_AB {
            let mut p = vec![0_u8; NAME_AB * 3];
            p[0..4].copy_from_slice(&u32::try_from(weiter).expect("short").to_le_bytes());
            assert_eq!(namen_lesen(&p), None, "{weiter}");
        }
        let mut p = vec![0_u8; NAME_AB];
        p[0..4].copy_from_slice(&u32::try_from(NAME_AB).expect("short").to_le_bytes());
        p[ATTRIBUTE_AB..ATTRIBUTE_AB + 4].copy_from_slice(&0x20_u32.to_le_bytes());
        p.extend(satz("cd", ATTR_ORDNER, true));
        assert_eq!(
            namen_lesen(&p),
            Some(vec![(String::new(), 0x20), ("cd".to_owned(), ATTR_ORDNER)])
        );
    }

    /// Only a folder without a reparse point is descended into; a file, a link of a folder (junction, symbolic link) and a link
    /// of a file go as themselves.
    #[test]
    fn nur_ein_ordner_ohne_umlenkung_wird_betreten() {
        assert_eq!(eintrag(ATTR_ORDNER), Eintrag::Absteigen);
        assert_eq!(eintrag(ATTR_ORDNER | 0x20), Eintrag::Absteigen);
        assert_eq!(eintrag(ATTR_ORDNER | ATTR_UMLENKUNG), Eintrag::Selbst);
        assert_eq!(eintrag(ATTR_UMLENKUNG), Eintrag::Selbst);
        assert_eq!(eintrag(0x20), Eintrag::Selbst);
        assert_eq!(eintrag(0), Eintrag::Selbst);
    }

    /// A running process lives; an ended one, a missing one and one of another person do not; any other error is unclear.
    #[test]
    fn das_urteil_ueber_einen_prozess() {
        assert_eq!(lebt_urteil(Ok(NOCH_AKTIV)), Some(true));
        assert_eq!(lebt_urteil(Ok(0)), Some(false));
        assert_eq!(lebt_urteil(Ok(1)), Some(false));
        assert_eq!(lebt_urteil(Ok(NOCH_AKTIV + 1)), Some(false));
        assert_eq!(lebt_urteil(Err(87)), Some(false));
        assert_eq!(lebt_urteil(Err(5)), Some(false));
        assert_eq!(lebt_urteil(Err(6)), None);
        assert_eq!(lebt_urteil(Err(0)), None);
    }
}

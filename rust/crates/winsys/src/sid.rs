//! Security identifiers in their binary form (`SID` of `winnt.h`) and their text form (`S-1-…`), read and written without the
//! system, so that the checks work on every system and can be tested there.
//!
//! Binary form: revision (1 byte, always 1), count of sub-authorities (1 byte, at most 15), identifier authority (6 bytes, big
//! endian), then each sub-authority as 4 bytes little endian. The length is therefore `8 + 4 * count`.

use std::fmt;

use crate::Fehler;

/// The most sub-authorities of a SID (`SID_MAX_SUB_AUTHORITIES`).
const UNTER_MAX: usize = 15;

/// A valid SID in its binary form.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Sid(Vec<u8>);

impl Sid {
    /// `S-1-5-18`, the account `SYSTEM`.
    #[must_use]
    pub fn system() -> Self {
        Self(vec![1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0])
    }

    /// `S-1-5-32-544`, the group of the administrators (`BUILTIN\Administrators`, `BA` in SDDL).
    #[must_use]
    pub fn administratoren() -> Self {
        Self(vec![1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 0x20, 0x02, 0, 0])
    }

    /// `S-1-5-80-<a>-<b>-<c>-<d>-<e>`, the SID of a virtual service account, whose five last sub-authorities are the 20 bytes
    /// `hash` (each sub-authority 4 of them, little endian, as the binary form stores it).
    pub(crate) fn dienst_aus_hash(hash: &[u8; 20]) -> Self {
        let mut b = vec![1, 6, 0, 0, 0, 0, 0, 5, 80, 0, 0, 0];
        b.extend_from_slice(hash);
        Self(b)
    }

    /// The SID at the start of `bytes`, with the length its head names; the bytes after it are not read. `None` when the bytes do
    /// not hold a whole SID of revision 1 with at most 15 sub-authorities.
    #[must_use]
    pub fn am_anfang(bytes: &[u8]) -> Option<Self> {
        let (&revision, rest) = bytes.split_first()?;
        let &anzahl = rest.first()?;
        let anzahl = usize::from(anzahl);
        if revision != 1 || anzahl > UNTER_MAX {
            return None;
        }
        bytes.get(..8 + 4 * anzahl).map(|b| Self(b.to_vec()))
    }

    /// The SID that fills `bytes` exactly. `None` for any other length or form.
    #[must_use]
    pub fn aus_bytes(bytes: &[u8]) -> Option<Self> {
        Self::am_anfang(bytes).filter(|s| s.0.len() == bytes.len())
    }

    /// The SID of the text `S-1-<authority>-<sub>…`: decimal numbers without a sign and without a leading zero, the authority
    /// below 2^48, each sub-authority below 2^32, at most 15 of them (as `ConvertStringSidToSidW`, without its hex form
    /// and its short names such as `SY`).
    ///
    /// # Errors
    /// [`Fehler::Form`] for any other text.
    pub fn aus_text(text: &str) -> Result<Self, Fehler> {
        let mut teile = text.split('-');
        if teile.next() != Some("S") || teile.next() != Some("1") {
            return Err(Fehler::Form);
        }
        let autoritaet = teile.next().and_then(zahl).ok_or(Fehler::Form)?;
        if autoritaet >= 1 << 48 {
            return Err(Fehler::Form);
        }
        let mut bytes = vec![1, 0];
        bytes.extend_from_slice(&autoritaet.to_be_bytes()[2..]);
        let mut anzahl = 0_u8;
        for teil in teile {
            let wert = zahl(teil)
                .and_then(|w| u32::try_from(w).ok())
                .ok_or(Fehler::Form)?;
            bytes.extend_from_slice(&wert.to_le_bytes());
            anzahl += 1;
            if usize::from(anzahl) > UNTER_MAX {
                return Err(Fehler::Form);
            }
        }
        bytes[1] = anzahl;
        Ok(Self(bytes))
    }

    /// The binary form.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// The identifier authority (5 for `NT AUTHORITY`, 15 for app packages).
    #[must_use]
    pub fn autoritaet(&self) -> u64 {
        let mut b = [0_u8; 8];
        b[2..].copy_from_slice(&self.0[2..8]);
        u64::from_be_bytes(b)
    }

    /// The sub-authorities in their order.
    #[must_use]
    pub fn unter(&self) -> Vec<u32> {
        self.0[8..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect()
    }

    /// The text form `S-1-…`.
    #[must_use]
    pub fn text(&self) -> String {
        let mut aus = format!("S-1-{}", self.autoritaet());
        for u in self.unter() {
            aus.push('-');
            aus.push_str(&u.to_string());
        }
        aus
    }

    /// Whether this is the SID of one app container: `S-1-15-2-` and exactly seven numbers (contract windows-einschluss,
    /// section Begriffe). `ALL APPLICATION PACKAGES` (`S-1-15-2-1`) and `ALL RESTRICTED APPLICATION PACKAGES` (`S-1-15-2-2`)
    /// have one number after the `2` and are no app container SID.
    #[must_use]
    pub fn ist_appcontainer(&self) -> bool {
        let unter = self.unter();
        self.autoritaet() == 15 && unter.len() == 8 && unter[0] == 2
    }

    /// Whether this is the SID of a capability named by text: `S-1-15-3-1024-` and exactly eight numbers, the form that
    /// `DeriveCapabilitySidsFromName` gives (contract windows-einschluss, addendum "Vorprobe V1", point 1: `S-1-15-3-1024-…`).
    /// The SID of an app container (`S-1-15-2-`) and a capability of the old numbered form (`S-1-15-3-1`) are none.
    #[must_use]
    pub fn ist_faehigkeit(&self) -> bool {
        let unter = self.unter();
        self.autoritaet() == 15 && unter.len() == 10 && unter[0] == 3 && unter[1] == 1024
    }
}

impl fmt::Debug for Sid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sid({})", self.text())
    }
}

/// A decimal number without a sign and without a leading zero (the `0` itself is allowed).
fn zahl(teil: &str) -> Option<u64> {
    let gut = !teil.is_empty()
        && teil.len() <= 20
        && teil.bytes().all(|b| b.is_ascii_digit())
        && (teil == "0" || !teil.starts_with('0'));
    if gut { teil.parse().ok() } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text and the binary form of fixed SIDs, there and back.
    #[test]
    fn text_und_bytes_hin_und_zurueck() {
        let system = Sid::aus_text("S-1-5-18").expect("SYSTEM");
        assert_eq!(system, Sid::system());
        assert_eq!(system.bytes(), [1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0]);
        assert_eq!(system.text(), "S-1-5-18");
        assert_eq!(format!("{system:?}"), "Sid(S-1-5-18)");
        let nutzer = "S-1-5-21-1004336348-1177238915-682003330-1001";
        let s = Sid::aus_text(nutzer).expect("user");
        assert_eq!(s.text(), nutzer);
        assert_eq!(s.bytes().len(), 8 + 4 * 5);
        assert_eq!(s.bytes()[1], 5);
        assert_eq!(&s.bytes()[8..12], 21_u32.to_le_bytes());
        assert_eq!(Sid::aus_bytes(s.bytes()), Some(s.clone()));
        assert_eq!(s.autoritaet(), 5);
        assert_eq!(
            s.unter(),
            [21, 1_004_336_348, 1_177_238_915, 682_003_330, 1001]
        );
        let welt = Sid::aus_text("S-1-1-0").expect("everyone");
        assert_eq!(welt.bytes(), [1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
        let gross = Sid::aus_text("S-1-281474976710655-4294967295").expect("bounds");
        assert_eq!(gross.autoritaet(), (1 << 48) - 1);
        assert_eq!(gross.unter(), [u32::MAX]);
        assert_eq!(Sid::aus_text("S-1-5").expect("no sub").bytes().len(), 8);
    }

    /// Texts outside the form are refused.
    #[test]
    fn falsche_texte_werden_abgelehnt() {
        for t in [
            "",
            "S",
            "S-1",
            "S-2-5-18",
            "s-1-5-18",
            "S-1-05-18",
            "S-1-5-018",
            "S-1-5--18",
            "S-1-5-18-",
            "S-1-5-+18",
            "S-1-5-4294967296",
            "S-1-281474976710656-1",
            "S-1-5-1-2-3-4-5-6-7-8-9-10-11-12-13-14-15-16",
            "S-1-0x5-18",
            "SY",
        ] {
            assert_eq!(Sid::aus_text(t), Err(Fehler::Form), "{t}");
        }
        let fuenfzehn = "S-1-5-1-2-3-4-5-6-7-8-9-10-11-12-13-14-15";
        assert_eq!(Sid::aus_text(fuenfzehn).map(|s| s.unter().len()), Ok(15));
        assert_eq!(Sid::aus_text("S-1-5-0").map(|s| s.unter()), Ok(vec![0]));
    }

    /// Binary forms with a wrong revision, too many sub-authorities or a wrong length are refused; `am_anfang` ignores what follows.
    #[test]
    fn falsche_bytes_werden_abgelehnt() {
        let s = Sid::system();
        let mut laenger = s.bytes().to_vec();
        laenger.push(7);
        assert_eq!(Sid::aus_bytes(&laenger), None);
        assert_eq!(Sid::am_anfang(&laenger), Some(s.clone()));
        assert_eq!(Sid::aus_bytes(&s.bytes()[..11]), None);
        assert_eq!(Sid::am_anfang(&s.bytes()[..11]), None);
        let mut revision = s.bytes().to_vec();
        revision[0] = 2;
        assert_eq!(Sid::aus_bytes(&revision), None);
        let mut zu_viele = vec![1, 16, 0, 0, 0, 0, 0, 5];
        zu_viele.extend(std::iter::repeat_n(0, 64));
        assert_eq!(Sid::am_anfang(&zu_viele), None);
        let mut genau = vec![1, 15, 0, 0, 0, 0, 0, 5];
        genau.extend(std::iter::repeat_n(0, 60));
        assert_eq!(Sid::aus_bytes(&genau).map(|s| s.unter().len()), Some(15));
        assert_eq!(Sid::am_anfang(&[]), None);
        assert_eq!(Sid::am_anfang(&[1]), None);
    }

    /// Only `S-1-15-2-` with seven numbers is an app container SID.
    #[test]
    fn nur_eine_container_sid_mit_sieben_zahlen() {
        let ja = Sid::aus_text("S-1-15-2-1-2-3-4-5-6-7").expect("form");
        assert!(ja.ist_appcontainer());
        for nein in [
            "S-1-15-2-1",
            "S-1-15-2-2",
            "S-1-15-2-1-2-3-4-5-6",
            "S-1-15-2-1-2-3-4-5-6-7-8",
            "S-1-15-3-1-2-3-4-5-6-7",
            "S-1-5-2-1-2-3-4-5-6-7",
            "S-1-5-18",
        ] {
            let s = Sid::aus_text(nein).expect("form");
            assert!(!s.ist_appcontainer(), "{nein}");
        }
    }

    /// Only `S-1-15-3-1024-` with eight numbers is the SID of a named capability.
    #[test]
    fn nur_eine_faehigkeit_mit_acht_zahlen() {
        let ja = Sid::aus_text("S-1-15-3-1024-1-2-3-4-5-6-7-8").expect("form");
        assert!(ja.ist_faehigkeit());
        assert!(!ja.ist_appcontainer());
        for nein in [
            "S-1-15-3-1024-1-2-3-4-5-6-7",
            "S-1-15-3-1024-1-2-3-4-5-6-7-8-9",
            "S-1-15-3-1025-1-2-3-4-5-6-7-8",
            "S-1-15-2-1024-1-2-3-4-5-6-7-8",
            "S-1-5-3-1024-1-2-3-4-5-6-7-8",
            "S-1-15-3-1",
            "S-1-15-2-1-2-3-4-5-6-7",
        ] {
            let s = Sid::aus_text(nein).expect("form");
            assert!(!s.ist_faehigkeit(), "{nein}");
        }
    }
}

//! The settings file (contract 2, `rust/spec/einstellungen/README.md`) with the block `mcp` of contract 6,
//! section 2.
//!
//! The crate `einstellungen` reads the file and checks every stage. This module keeps the typed result of the
//! crate and the view of the block `mcp` that the point needs, with the deadlines as `i64`.

use std::collections::{BTreeMap, BTreeSet};

use ::einstellungen as datei;

use crate::Code;

/// One MCP server of the block `mcp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    /// Tool names that only read. Every other name writes (contract 6, A89).
    pub lesen: BTreeSet<String>,
    /// Option "release per write call" (default on).
    pub freigabe: bool,
    /// Longest deadline for the decision of a human.
    pub frist_ms: i64,
    /// Deadline for redeeming after the release.
    pub einloesefrist_ms: i64,
    /// Tool names of the class `umkehrbar` (section 19.1); empty until contract 2 knows the list (section 19.3).
    pub umkehrbar: BTreeSet<String>,
    /// Start of the day after `review_by` in ms (UTC): from then on the server is locked (section 19.2); `None` without a date.
    pub gesperrt_ab_ms: Option<i64>,
    /// Whether an admin released the inventory of this server (contract 2, `inventar_freigegeben`, default `false`). Without it
    /// the point refuses every request of the hub for the server, of every class (section 21).
    pub inventar_freigegeben: bool,
}

/// A checked settings file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einstellungen {
    /// The typed file as the crate `einstellungen` returns it: routes, models, customers.
    pub datei: datei::Einstellungen,
    /// The MCP servers by key; empty without a block `mcp`.
    pub mcp: BTreeMap<String, Server>,
}

/// A deadline of the crate (`u64`) as `i64`; a value that does not fit is refused.
fn frist(ms: u64) -> Result<i64, Code> {
    i64::try_from(ms).map_err(|_| Code::FRIST_BEREICH)
}

/// Reads and checks a settings file through the crate `einstellungen`.
///
/// # Errors
/// The code and the reason of the crate for the first violated stage (`einst.*`), also for a violation that
/// this version of the point does not know; `einst.frist_bereich` when a deadline does not fit in `i64`.
pub fn lesen(bytes: &[u8]) -> Result<Einstellungen, Code> {
    let datei = datei::lesen(bytes)?;
    let mcp = datei
        .mcp()
        .iter()
        .map(|server| {
            let eintrag = Server {
                lesen: server.lesen().iter().cloned().collect(),
                freigabe: server.freigabe(),
                frist_ms: frist(server.frist_ms())?,
                einloesefrist_ms: frist(server.einloesefrist_ms())?,
                umkehrbar: server.umkehrbar().iter().cloned().collect(),
                gesperrt_ab_ms: server
                    .gesperrt_ab_ms()
                    .map(|ms| i64::try_from(ms).map_err(|_| Code::FRIST_BEREICH))
                    .transpose()?,
                inventar_freigegeben: server.inventar_freigegeben(),
            };
            Ok((server.name().to_owned(), eintrag))
        })
        .collect::<Result<_, Code>>()?;
    Ok(Einstellungen { datei, mcp })
}

// ---- Section 19: three tool classes and the review date of a server (addendum 18.12.2026) ----

/// The class of a tool (contract 6, section 19.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Klasse {
    /// Reads only: no request.
    Lesen,
    /// Changes something that can be undone: a request without a human (`ohne_freigabe`).
    Umkehrbar,
    /// Everything else, also every name without a class: always the release of a human (section 21).
    Unumkehrbar,
}

impl Klasse {
    /// The name of the class as the contracts write it.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Lesen => "lesen",
            Self::Umkehrbar => "umkehrbar",
            Self::Unumkehrbar => "unumkehrbar",
        }
    }
}

impl Server {
    /// The class of `werkzeug`; a name in no list is `unumkehrbar` (A89, fail closed).
    #[must_use]
    pub fn klasse(&self, werkzeug: &str) -> Klasse {
        if self.lesen.contains(werkzeug) {
            Klasse::Lesen
        } else if self.umkehrbar.contains(werkzeug) {
            Klasse::Umkehrbar
        } else {
            Klasse::Unumkehrbar
        }
    }

    /// Whether the review date of the server has passed at `jetzt_ms` (section 19.2).
    #[must_use]
    pub fn gesperrt(&self, jetzt_ms: i64) -> bool {
        self.gesperrt_ab_ms.is_some_and(|ab| jetzt_ms >= ab)
    }
}

/// The start of the day after the date `JJJJ-MM-TT` in ms since 1970 (UTC), or `None` for a text that is not a valid calendar
/// day from the year 1970 (section 19.2).
#[must_use]
pub fn sperre_ab_ms(datum: &str) -> Option<i64> {
    let b = datum.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let zahl = |r: std::ops::Range<usize>| -> Option<i64> {
        let t = datum.get(r)?;
        if !t.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        t.parse().ok()
    };
    let (j, m, t) = (zahl(0..4)?, zahl(5..7)?, zahl(8..10)?);
    let schalt = (j % 4 == 0 && j % 100 != 0) || j % 400 == 0;
    let tage_im_monat = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if schalt => 29,
        2 => 28,
        _ => return None,
    };
    if j < 1970 || !(1..=tage_im_monat).contains(&t) {
        return None;
    }
    // days from 1970-01-01 to the date (the civil-day count of H. Hinnant), plus one for the day after
    let (jahr_ab_maerz, monat_ab_maerz) = if m <= 2 { (j - 1, m + 9) } else { (j, m - 3) };
    let ara = jahr_ab_maerz.div_euclid(400);
    let jahr_der_ara = jahr_ab_maerz - ara * 400;
    let tag_im_jahr = (153 * monat_ab_maerz + 2) / 5 + t - 1;
    let tag_der_ara = jahr_der_ara * 365 + jahr_der_ara / 4 - jahr_der_ara / 100 + tag_im_jahr;
    let tage = ara * 146_097 + tag_der_ara - 719_468;
    Some((tage + 1) * 86_400_000)
}

#[cfg(test)]
mod tests {
    use super::frist;
    use crate::Code;

    #[test]
    fn a_deadline_that_does_not_fit_is_refused() {
        assert_eq!(frist(0), Ok(0));
        assert_eq!(frist(60_000), Ok(60_000));
        assert_eq!(frist(i64::MAX as u64), Ok(i64::MAX));
        assert_eq!(frist(i64::MAX as u64 + 1), Err(Code::FRIST_BEREICH));
        assert_eq!(frist(u64::MAX), Err(Code::FRIST_BEREICH));
        assert_eq!(Code::FRIST_BEREICH.code(), "einst.frist_bereich");
        assert_eq!(Code::FRIST_BEREICH.grund(), "Frist ausserhalb des Bereichs");
    }

    #[test]
    fn the_review_date_locks_from_the_next_day_utc() {
        use super::sperre_ab_ms;
        assert_eq!(sperre_ab_ms("1970-01-01"), Some(86_400_000));
        // 2026-12-18 is day 20 805 after 1970-01-01
        assert_eq!(sperre_ab_ms("2026-12-18"), Some(20_806 * 86_400_000));
        assert_eq!(
            sperre_ab_ms("2028-02-29"),
            sperre_ab_ms("2028-02-28").map(|t| t + 86_400_000)
        );
        assert_eq!(
            sperre_ab_ms("2028-03-01"),
            sperre_ab_ms("2028-02-29").map(|t| t + 86_400_000)
        );
        assert_eq!(
            sperre_ab_ms("2000-12-31"),
            sperre_ab_ms("2001-01-01").map(|t| t - 86_400_000)
        );
        for falsch in [
            "2027-02-29",
            "1900-02-29",
            "1969-12-31",
            "2026-13-01",
            "2026-00-10",
            "2026-04-31",
            "2026-1-01",
            "2026-01-1 ",
            "+026-01-01",
            "2026/01/01",
            "",
            "2026-01-001",
        ] {
            assert_eq!(sperre_ab_ms(falsch), None, "{falsch}");
        }
    }
}

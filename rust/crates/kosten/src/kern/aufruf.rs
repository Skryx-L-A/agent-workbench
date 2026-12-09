//! The call of the program (contract `kosten-auswertung`, section 2) and the month `JJJJ-MM`.

/// The longest period in months, both ends included.
pub const MONATE_MAX: i64 = 120;

/// A month in UTC as a number: year times 12 plus month minus 1. The order of the numbers is the order of the months.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Monat(pub i64);

impl Monat {
    /// Reads `JJJJ-MM` with a month from 01 to 12; anything else is `None`.
    #[must_use]
    pub fn lesen(text: &str) -> Option<Self> {
        let b = text.as_bytes();
        if b.len() != 7 || b[4] != b'-' {
            return None;
        }
        let jahr = ziffern(&b[..4])?;
        let monat = ziffern(&b[5..])?;
        if !(1..=12).contains(&monat) {
            return None;
        }
        Some(Self(jahr * 12 + monat - 1))
    }

    /// The month as `JJJJ-MM`.
    #[must_use]
    pub fn text(self) -> String {
        format!(
            "{:04}-{:02}",
            self.0.div_euclid(12),
            self.0.rem_euclid(12) + 1
        )
    }
}

/// The value of a run of ASCII digits; `None` when one byte is not a digit.
fn ziffern(b: &[u8]) -> Option<i64> {
    b.iter().try_fold(0_i64, |summe, &z| {
        z.is_ascii_digit().then(|| summe * 10 + i64::from(z - b'0'))
    })
}

/// The subcommand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Befehl {
    /// `auswertung`: sums, budgets and the export.
    Auswertung,
    /// `aufrufe`: the cost of each call.
    Aufrufe,
}

/// A checked call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The subcommand.
    pub befehl: Befehl,
    /// The folder of the chain.
    pub protokoll: String,
    /// The first month of the period.
    pub von: Monat,
    /// The last month of the period.
    pub bis: Monat,
    /// The new export file, only with `auswertung`.
    pub export: Option<String>,
}

/// Reads the arguments after the program name. `None` is a wrong call (exit 64): no or an unknown subcommand, an unknown
/// switch, a switch without value or twice, an argument without switch, a missing `--protokoll`, `--von` or `--bis`, a
/// month not of the form `JJJJ-MM`, `--von` after `--bis`, more than [`MONATE_MAX`] months, `--export` with `aufrufe`.
#[must_use]
pub fn lesen(args: &[String]) -> Option<Aufruf> {
    let (erstes, rest) = args.split_first()?;
    let befehl = match erstes.as_str() {
        "auswertung" => Befehl::Auswertung,
        "aufrufe" => Befehl::Aufrufe,
        _ => return None,
    };
    let mut protokoll = None;
    let mut von = None;
    let mut bis = None;
    let mut export = None;
    let mut stelle = 0;
    while let Some(schalter) = rest.get(stelle) {
        let platz = match schalter.as_str() {
            "--protokoll" => &mut protokoll,
            "--von" => &mut von,
            "--bis" => &mut bis,
            "--export" => &mut export,
            _ => return None,
        };
        let wert = rest.get(stelle + 1)?;
        if wert.starts_with("--") || platz.is_some() {
            return None;
        }
        *platz = Some(wert.clone());
        stelle += 2;
    }
    let von = Monat::lesen(&von?)?;
    let bis = Monat::lesen(&bis?)?;
    if von > bis || bis.0 - von.0 >= MONATE_MAX {
        return None;
    }
    if befehl == Befehl::Aufrufe && export.is_some() {
        return None;
    }
    Some(Aufruf {
        befehl,
        protokoll: protokoll?,
        von,
        bis,
        export,
    })
}

#[cfg(test)]
mod tests {
    use super::{Monat, lesen};

    fn args(teile: &[&str]) -> Vec<String> {
        teile.iter().map(|t| (*t).to_owned()).collect()
    }

    #[test]
    fn monat_liest_und_schreibt() {
        assert_eq!(Monat::lesen("2026-12"), Some(Monat(2026 * 12 + 11)));
        assert_eq!(Monat::lesen("2026-01"), Some(Monat(2026 * 12)));
        assert_eq!(Monat(2026 * 12 + 11).text(), "2026-12");
        assert_eq!(Monat(2026 * 12).text(), "2026-01");
        assert_eq!(Monat(7 * 12 + 2).text(), "0007-03");
        for falsch in [
            "2026-00", "2026-13", "2026-1", "2026-123", "2026/12", "20a6-12", "2026-1a", "",
        ] {
            assert_eq!(Monat::lesen(falsch), None, "{falsch}");
        }
    }

    #[test]
    fn grenze_von_120_monaten() {
        let gut = lesen(&args(&[
            "auswertung",
            "--protokoll",
            "o",
            "--von",
            "2017-01",
            "--bis",
            "2026-12",
        ]));
        assert!(gut.is_some());
        let schlecht = lesen(&args(&[
            "auswertung",
            "--protokoll",
            "o",
            "--von",
            "2016-12",
            "--bis",
            "2026-12",
        ]));
        assert!(schlecht.is_none());
        let gleich = lesen(&args(&[
            "aufrufe",
            "--protokoll",
            "o",
            "--von",
            "2026-12",
            "--bis",
            "2026-12",
        ]));
        assert_eq!(
            gleich.map(|a| (a.von, a.bis, a.export)),
            Some((Monat(2026 * 12 + 11), Monat(2026 * 12 + 11), None))
        );
    }

    #[test]
    fn protokoll_fehlt() {
        assert!(
            lesen(&args(&[
                "auswertung",
                "--von",
                "2026-12",
                "--bis",
                "2026-12"
            ]))
            .is_none()
        );
    }

    #[test]
    fn export_wird_gelesen() {
        let a = lesen(&args(&[
            "auswertung",
            "--export",
            "e",
            "--protokoll",
            "o",
            "--von",
            "2026-11",
            "--bis",
            "2026-12",
        ]));
        assert_eq!(
            a.map(|a| (a.protokoll, a.export)),
            Some(("o".to_owned(), Some("e".to_owned())))
        );
    }
}

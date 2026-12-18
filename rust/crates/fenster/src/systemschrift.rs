//! The font and the text size of the system (contract `seite`, OF4 point 1 and OF14 point 10).
//!
//! Under Windows the base font of the window (the proportional family and the bold cut) is Segoe UI from the folder `Fonts` of
//! the system. The window reads the files there and never ships them. The folder of Windows comes from the system
//! (`winsys::windows_ordner`, `GetSystemWindowsDirectoryW`), never from the environment. A missing, unreadable or malformed file
//! leaves the fixed fonts of [`crate::schriften`] in place, with one line on stderr, and the window starts.
//!
//! The text size is the setting "Make text bigger" of Windows (`winsys::textgroesse`, 100 to 225 percent). The window takes it
//! as the zoom factor of egui on top of the scaling of the display, and reads it again whenever the window gets the focus back.
//!
//! Only the real window (`main.rs`) calls [`laden`] and sets [`textgroesse`]; [`crate::einrichten`], the pictures of OF13 and
//! every test keep the fixed fonts and the factor 1, so that the pictures stay the same on every system.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use egui::FontFamily;

/// The name of the regular cut of the system in the font definitions.
pub const SYSTEM: &str = "System";

/// The name of the bold cut of the system in the font definitions.
pub const SYSTEM_FETT: &str = "System-Fett";

/// The file of the regular cut below the folder `Fonts` of Windows (Segoe UI).
pub const SEGOE: &str = "segoeui.ttf";

/// The file of the bold cut below the folder `Fonts` of Windows (Segoe UI Bold).
pub const SEGOE_FETT: &str = "segoeuib.ttf";

/// The largest font file the window reads (Segoe UI is about 1 MB).
pub const GROESSTE_DATEI: u64 = 32 * 1024 * 1024;

/// The tables a font needs for egui: character map, header, horizontal metrics and glyph count.
const TABELLEN: [&[u8; 4]; 5] = [b"cmap", b"head", b"hhea", b"hmtx", b"maxp"];

/// The font files of the system, read and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Systemschrift {
    /// The regular cut, the first font of the proportional family.
    pub regulaer: Vec<u8>,
    /// The bold cut, the first font of the bold family; without it the bold cut of the crate stays.
    pub fett: Option<Vec<u8>>,
}

/// Checks that `daten` is one font egui can take: a table directory of TrueType or OpenType (not a collection) whose records
/// lie inside the file, with the tables of [`TABELLEN`]. egui panics on a font it cannot parse, so the window checks first.
///
/// # Errors
/// A short reason in German for the line on stderr.
pub fn pruefen(daten: &[u8]) -> Result<(), &'static str> {
    let u16_bei = |o: usize| -> Option<usize> {
        let b = daten.get(o..o + 2)?;
        Some(usize::from(u16::from_be_bytes([b[0], b[1]])))
    };
    let u32_bei = |o: usize| -> Option<usize> {
        let b = daten.get(o..o + 4)?;
        usize::try_from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])).ok()
    };
    let version = daten.get(0..4).ok_or("zu kurz")?;
    if ![&[0x00, 0x01, 0x00, 0x00][..], &b"OTTO"[..], &b"true"[..]].contains(&version) {
        return Err("keine TrueType- oder OpenType-Schrift");
    }
    let zahl = u16_bei(4).ok_or("zu kurz")?;
    let mut gefunden = 0;
    for i in 0..zahl {
        let satz = 12 + 16 * i;
        let tag = daten
            .get(satz..satz + 4)
            .ok_or("Tabellenverzeichnis abgeschnitten")?;
        let anfang = u32_bei(satz + 8).ok_or("Tabellenverzeichnis abgeschnitten")?;
        let laenge = u32_bei(satz + 12).ok_or("Tabellenverzeichnis abgeschnitten")?;
        if anfang
            .checked_add(laenge)
            .is_none_or(|ende| ende > daten.len())
        {
            return Err("Tabelle ausserhalb der Datei");
        }
        if TABELLEN.iter().any(|t| &t[..] == tag) {
            gefunden += 1;
        }
    }
    if gefunden < TABELLEN.len() {
        return Err("Tabelle fehlt");
    }
    Ok(())
}

/// Reads the font file `pfad`: at most [`GROESSTE_DATEI`] bytes, checked by [`pruefen`].
///
/// # Errors
/// One line for stderr with the path and the reason.
pub fn datei_lesen(pfad: &Path) -> Result<Vec<u8>, String> {
    let fehler = |grund: &str| {
        format!(
            "werkbank-fenster: Systemschrift {} nicht genutzt: {grund}",
            pfad.display()
        )
    };
    let quelle = std::fs::File::open(pfad).map_err(|e| fehler(&e.to_string()))?;
    let mut daten = Vec::new();
    quelle
        .take(GROESSTE_DATEI + 1)
        .read_to_end(&mut daten)
        .map_err(|e| fehler(&e.to_string()))?;
    if u64::try_from(daten.len()).unwrap_or(u64::MAX) > GROESSTE_DATEI {
        return Err(fehler("Datei zu gross"));
    }
    pruefen(&daten).map_err(fehler)?;
    Ok(daten)
}

/// The fonts of Segoe UI from the folder `fonts`: the regular cut is needed, the bold one is optional. The lines are for stderr,
/// one for each file that could not be used.
#[must_use]
pub fn aus_ordner(fonts: &Path) -> (Option<Systemschrift>, Vec<String>) {
    let mut zeilen = Vec::new();
    let regulaer = match datei_lesen(&fonts.join(SEGOE)) {
        Ok(d) => d,
        Err(z) => {
            zeilen.push(z);
            return (None, zeilen);
        }
    };
    let fett = match datei_lesen(&fonts.join(SEGOE_FETT)) {
        Ok(d) => Some(d),
        Err(z) => {
            zeilen.push(z);
            None
        }
    };
    (Some(Systemschrift { regulaer, fett }), zeilen)
}

/// The font of the system for this window: under Windows Segoe UI from `<folder of Windows>\Fonts`; elsewhere none yet (OF4
/// point 1, open point in OF14 point 10), without a line.
#[must_use]
pub fn laden() -> (Option<Systemschrift>, Vec<String>) {
    if cfg!(windows) {
        match winsys::windows_ordner() {
            Ok(w) => aus_ordner(&w.join("Fonts")),
            Err(e) => (
                None,
                vec![format!(
                    "werkbank-fenster: Systemschrift nicht genutzt: Ordner von Windows unbekannt ({e})"
                )],
            ),
        }
    } else {
        (None, Vec::new())
    }
}

/// The fonts of the window with the font of the system in front: its regular cut first in the proportional family, its bold cut
/// first in the bold family [`crate::FETT`]. The monospace family of the terminal stays (OF4 point 2). Without `system` these are
/// the fonts of [`crate::schriften`].
#[must_use]
pub fn schriften_mit(system: Option<&Systemschrift>) -> egui::FontDefinitions {
    let mut d = crate::schriften();
    let Some(s) = system else {
        return d;
    };
    d.font_data.insert(
        SYSTEM.to_owned(),
        Arc::new(egui::FontData::from_owned(s.regulaer.clone())),
    );
    d.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, SYSTEM.to_owned());
    let fett = d
        .families
        .entry(FontFamily::Name(crate::FETT.into()))
        .or_default();
    if let Some(f) = &s.fett {
        fett.insert(0, SYSTEM_FETT.to_owned());
        d.font_data.insert(
            SYSTEM_FETT.to_owned(),
            Arc::new(egui::FontData::from_owned(f.clone())),
        );
    }
    d
}

/// The factor of the setting "Make text bigger": 100 to 225 percent as 1.0 to 2.25; every other value and a missing one give 1.0.
#[must_use]
pub fn faktor(prozent: Option<u32>) -> f32 {
    match prozent {
        Some(p @ 100..=225) => f32::from(u8::try_from(p).unwrap_or(100)) / 100.0,
        _ => 1.0,
    }
}

/// The text size of the system as a factor (under Windows [`faktor`] of `winsys::textgroesse`; elsewhere 1.0).
#[must_use]
pub fn textgroesse() -> f32 {
    faktor(winsys::textgroesse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table directory with the tables `tags`, each 4 bytes long behind the directory.
    fn schrift(version: [u8; 4], tags: &[&[u8; 4]]) -> Vec<u8> {
        let zahl = u16::try_from(tags.len()).expect("few tables");
        let mut d = version.to_vec();
        d.extend_from_slice(&zahl.to_be_bytes());
        d.extend_from_slice(&[0; 6]);
        let daten_anfang = 12 + 16 * tags.len();
        for (i, t) in tags.iter().enumerate() {
            d.extend_from_slice(&t[..]);
            d.extend_from_slice(&[0; 4]);
            let anfang = u32::try_from(daten_anfang + 4 * i).expect("small");
            d.extend_from_slice(&anfang.to_be_bytes());
            d.extend_from_slice(&4_u32.to_be_bytes());
        }
        d.resize(daten_anfang + 4 * tags.len(), 0);
        d
    }

    #[test]
    fn a_font_with_its_tables_passes() {
        for v in [&[0, 1, 0, 0], b"OTTO", b"true"] {
            assert_eq!(pruefen(&schrift(*v, &TABELLEN)), Ok(()));
        }
        // the font of this crate passes too
        assert_eq!(pruefen(crate::UBUNTU), Ok(()));
    }

    #[test]
    fn a_broken_font_is_refused_before_egui_sees_it() {
        assert_eq!(pruefen(b""), Err("zu kurz"));
        assert_eq!(pruefen(b"\0\x01\0\0"), Err("zu kurz"));
        // a collection, a picture, text
        assert!(pruefen(&schrift(*b"ttcf", &TABELLEN)).is_err());
        assert!(pruefen(b"\x89PNG\r\n\x1a\n0000").is_err());
        // a table is missing
        assert_eq!(
            pruefen(&schrift([0, 1, 0, 0], &TABELLEN[..4])),
            Err("Tabelle fehlt")
        );
        // the file ends inside the directory or inside a table
        let ganz = schrift([0, 1, 0, 0], &TABELLEN);
        assert_eq!(
            pruefen(&ganz[..20]),
            Err("Tabellenverzeichnis abgeschnitten")
        );
        assert_eq!(
            pruefen(&ganz[..ganz.len() - 1]),
            Err("Tabelle ausserhalb der Datei")
        );
        // an offset near the end of the address space does not overflow
        let mut weit = ganz.clone();
        weit[20..24].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(pruefen(&weit), Err("Tabelle ausserhalb der Datei"));
    }

    #[test]
    fn missing_or_broken_files_leave_the_fixed_fonts() {
        let ordner =
            std::env::temp_dir().join(format!("fenster-systemschrift-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        // no file: no font, one line naming the file
        let (s, zeilen) = aus_ordner(&ordner);
        assert!(s.is_none());
        assert_eq!(zeilen.len(), 1);
        assert!(
            zeilen[0].starts_with("werkbank-fenster: Systemschrift "),
            "{zeilen:?}"
        );
        assert!(zeilen[0].contains(SEGOE), "{zeilen:?}");
        // a broken regular cut: the same
        std::fs::write(ordner.join(SEGOE), b"keine Schrift").expect("write");
        let (s, zeilen) = aus_ordner(&ordner);
        assert!(s.is_none());
        assert!(
            zeilen[0].ends_with("keine TrueType- oder OpenType-Schrift"),
            "{zeilen:?}"
        );
        // a good regular cut without the bold one: the font, one line for the bold file
        std::fs::write(ordner.join(SEGOE), crate::UBUNTU).expect("write");
        let (s, zeilen) = aus_ordner(&ordner);
        assert_eq!(
            s,
            Some(Systemschrift {
                regulaer: crate::UBUNTU.to_vec(),
                fett: None
            })
        );
        assert_eq!(zeilen.len(), 1);
        assert!(zeilen[0].contains(SEGOE_FETT), "{zeilen:?}");
        // both cuts: no line
        std::fs::write(ordner.join(SEGOE_FETT), crate::UBUNTU).expect("write");
        let (s, zeilen) = aus_ordner(&ordner);
        assert!(s.is_some_and(|s| s.fett.is_some()));
        assert!(zeilen.is_empty(), "{zeilen:?}");
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn a_file_above_the_limit_is_not_read() {
        let ordner = std::env::temp_dir().join(format!("fenster-gross-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("folder");
        let pfad = ordner.join(SEGOE);
        let datei = std::fs::File::create(&pfad).expect("file");
        datei.set_len(GROESSTE_DATEI + 1).expect("length");
        let e = datei_lesen(&pfad).expect_err("too big");
        assert!(e.ends_with("Datei zu gross"), "{e}");
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn the_font_of_the_system_comes_first_and_the_terminal_keeps_its_font() {
        let fest = crate::schriften();
        assert_eq!(schriften_mit(None).families, fest.families);
        let s = Systemschrift {
            regulaer: crate::UBUNTU.to_vec(),
            fett: Some(crate::UBUNTU.to_vec()),
        };
        let d = schriften_mit(Some(&s));
        let prop = &d.families[&FontFamily::Proportional];
        assert_eq!(prop[0], SYSTEM);
        assert_eq!(prop[1..], fest.families[&FontFamily::Proportional][..]);
        let fette_familie = &d.families[&FontFamily::Name(crate::FETT.into())];
        assert_eq!(fette_familie[0], SYSTEM_FETT);
        assert_eq!(
            d.families[&FontFamily::Monospace],
            fest.families[&FontFamily::Monospace]
        );
        // without the bold file the bold family stays as it was
        let ohne_fett = schriften_mit(Some(&Systemschrift {
            regulaer: crate::UBUNTU.to_vec(),
            fett: None,
        }));
        assert_eq!(
            ohne_fett.families[&FontFamily::Name(crate::FETT.into())],
            fest.families[&FontFamily::Name(crate::FETT.into())]
        );
        assert!(!ohne_fett.font_data.contains_key(SYSTEM_FETT));
        // egui takes the fonts: a run draws text with them
        let ctx = egui::Context::default();
        ctx.set_fonts(d);
        let mut aus = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label("Grundschrift ÄÖÜ");
        });
        aus.textures_delta.clear();
    }

    #[test]
    fn the_text_size_takes_the_range_of_windows() {
        assert!((faktor(Some(100)) - 1.0).abs() < f32::EPSILON);
        assert!((faktor(Some(150)) - 1.5).abs() < f32::EPSILON);
        assert!((faktor(Some(225)) - 2.25).abs() < f32::EPSILON);
        for falsch in [None, Some(0), Some(99), Some(226), Some(u32::MAX)] {
            assert!((faktor(falsch) - 1.0).abs() < f32::EPSILON, "{falsch:?}");
        }
        // outside Windows there is no such setting
        if !cfg!(windows) {
            assert!((textgroesse() - 1.0).abs() < f32::EPSILON);
            assert_eq!(laden(), (None, Vec::new()));
        }
    }
}

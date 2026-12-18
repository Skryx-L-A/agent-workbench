//! App window of the pilot (contract `seite`, part surface, OF14; decision of the operator E5, 26.11.2026): the
//! terminal view with the operating paths of scope pilot, in egui.
//!
//! - [`fenster`]: draws, reads the view core and sends the events of the view.
//! - [`weg`]: the narrow interface to the service; [`lokal`] is the local path (gap L11, DI-L11), [`attrappe`] the mock-up
//!   of the tests and the pictures.
//! - [`bedienwege`]: the table of section 2 and the rule which operating path shows (OF7, OF8).
//! - [`gestalt`]: every measure and role colour (OF2, OF3). [`merken`]: what the window keeps per device (L8).
//! - [`akzent`]: the accent colour of the system under macOS for the frame of the active tile.
//! - [`tasten`], [`terminal`]: keyboard and terminal picture. [`ziel`]: the fields of the gaps, read only for the mock-up.
//! - [`bild`]: pictures without a window (OF13). [`zufall`]: the randomness of the start identifier.
//! - [`systemschrift`]: the font and the text size of the system (OF4 point 1, OF14 point 10), for the real window only.
//!
//! The logic of the sessions lives in the view core of the crate `ansicht` ([`ansicht::kern::Kern`]), the same the
//! browser view uses; the window has no second copy of it.

pub mod akzent;
pub mod attrappe;
pub mod bedienwege;
pub mod bild;
pub mod einstellungstexte;
pub mod fenster;
pub mod gestalt;
pub mod kasten;
pub mod lokal;
pub mod menue;
pub mod merken;
pub mod symbole;
pub mod systemschrift;
pub mod tasten;
pub mod terminal;
pub mod weg;
pub mod ziel;
pub mod zufall;

use std::sync::Arc;

use egui::{FontFamily, FontId, RichText, TextStyle};

use crate::attrappe::{Attrappe, Form, Griff};
use crate::fenster::{Fenster, Reiter, Seite, Szene};
use crate::gestalt::MASSE;
use crate::merken::Merken;

/// The notice of the files taken into this crate (README.md, section "Code taken from other projects");
/// `werkbank-fenster --licenses` prints it.
pub const NOTICE: &str = include_str!("../NOTICE");

/// The family of the bold cut: Ubuntu at weight 700, then the fonts of egui for the characters it lacks.
pub const FETT: &str = "fett";

/// The font file of the bold cut, `Ubuntu[wdth,wght].ttf` of the Ubuntu package `fonts-ubuntu` (Ubuntu-font-1.0,
/// origin and checksums in `NOTICE`).
///
/// OF4 point 1: under Windows the window takes Segoe UI of the system in front of it ([`systemschrift`]); elsewhere, without
/// a readable font of the system and in every picture and test it is the bold cut. The fonts of egui have no bold cut, so
/// without it every bold text of the window would be regular. At weight 400 it is also the named fallback of A191
/// ([`RUECKFALL`]) for characters the fonts of egui and of the system lack.
pub(crate) const UBUNTU: &[u8] = include_bytes!("../schriften/Ubuntu-wdth-wght.ttf");

/// The named fallback of A191: the same file at weight 400, the last font of the proportional and the monospace family.
/// It draws only characters the fonts of egui lack, such as the check mark ✓ (U+2713), which none of them has.
pub const RUECKFALL: &str = "Ubuntu-Rueckfall";

/// The fonts of the window: those of egui, the named fallback [`RUECKFALL`] after them and the bold family [`FETT`].
#[must_use]
pub fn schriften() -> egui::FontDefinitions {
    let mut d = egui::FontDefinitions::default();
    let mut rueckfall = egui::FontData::from_static(UBUNTU);
    rueckfall.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", 400.0)]);
    d.font_data
        .insert(RUECKFALL.to_owned(), Arc::new(rueckfall));
    for f in [FontFamily::Proportional, FontFamily::Monospace] {
        d.families.entry(f).or_default().push(RUECKFALL.to_owned());
    }
    let mut fett = egui::FontData::from_static(UBUNTU);
    fett.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", 700.0)]);
    d.font_data.insert("Ubuntu-Bold".to_owned(), Arc::new(fett));
    let mut familie = vec!["Ubuntu-Bold".to_owned()];
    familie.extend(
        d.families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
    d.families.insert(FontFamily::Name(FETT.into()), familie);
    d
}

/// Bold text in the window: the bold cut and the strong colour of egui.
pub trait Fett {
    /// This text in the bold cut.
    #[must_use]
    fn fett(self) -> Self;
}

impl Fett for RichText {
    fn fett(self) -> Self {
        self.strong().family(FontFamily::Name(FETT.into()))
    }
}

/// Sets the fonts, text sizes and spacing of the window (OF4) on a context.
pub fn einrichten(ctx: &egui::Context) {
    ctx.set_fonts(schriften());
    ctx.all_styles_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(MASSE.schrift_grund));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(MASSE.schrift_grund));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(MASSE.schrift_klein));
        s.text_styles.insert(
            TextStyle::Heading,
            FontId::proportional(MASSE.schrift_titel + 3.0),
        );
        s.text_styles.insert(
            TextStyle::Monospace,
            FontId::monospace(MASSE.schrift_terminal),
        );
        s.spacing.item_spacing = egui::vec2(MASSE.abstand, MASSE.abstand);
        s.spacing.button_padding = egui::vec2(8.0, 4.0);
        s.spacing.interact_size.y = 26.0;
    });
}

/// A window on a new mock-up of form `form`, with the defaults of [`Merken`] and no file.
#[must_use]
pub fn mit_attrappe(form: Form) -> (Fenster, Griff) {
    let (a, griff) = Attrappe::neu(form);
    (Fenster::neu(Box::new(a), Merken::default(), None), griff)
}

/// The pictures of OF13: name, situation, whether the viewer is an admin.
#[must_use]
pub fn szenen() -> Vec<(&'static str, Szene, bool)> {
    vec![
        ("orchestrator-inspektor-zu", Szene::OrchestratorZu, false),
        (
            "orchestrator-freigaben",
            Szene::OrchestratorOffen(Reiter::Freigaben),
            false,
        ),
        (
            "orchestrator-ordner",
            Szene::OrchestratorOffen(Reiter::Ordner),
            false,
        ),
        ("worker-kacheln", Szene::WorkerKacheln, false),
        ("worker-einzeln", Szene::WorkerEinzeln, false),
        ("worker-liste", Szene::WorkerListe, false),
        ("sitzungen-leer", Szene::SitzungenLeer, false),
        (
            "sitzungen-beendet",
            Szene::SitzungenGewaehlt("s-3".to_owned()),
            false,
        ),
        (
            "sitzungen-laufend",
            Szene::SitzungenGewaehlt("s-1".to_owned()),
            false,
        ),
        ("liste-zustaende", Szene::Zustaende, false),
        (
            "menue-laufend",
            Szene::Kontextmenue("s-1".to_owned()),
            false,
        ),
        (
            "menue-pausiert",
            Szene::Kontextmenue("s-5".to_owned()),
            false,
        ),
        (
            "einstellungen-aussehen-nutzer",
            Szene::Einstellungen(Seite::Aussehen),
            false,
        ),
        (
            "einstellungen-sitzung-nutzer",
            Szene::Einstellungen(Seite::Sitzung),
            false,
        ),
        (
            "einstellungen-programme-nutzer",
            Szene::Einstellungen(Seite::Harnesses),
            false,
        ),
        (
            "einstellungen-erlaubnisse-nutzer",
            Szene::Einstellungen(Seite::Erlaubnisse),
            false,
        ),
        (
            "einstellungen-aufsicht-nutzer",
            Szene::Einstellungen(Seite::Aufsicht),
            false,
        ),
        (
            "einstellungen-aussehen-admin",
            Szene::Einstellungen(Seite::Aussehen),
            true,
        ),
        (
            "einstellungen-sitzung-admin",
            Szene::Einstellungen(Seite::Sitzung),
            true,
        ),
        (
            "einstellungen-programme-admin",
            Szene::Einstellungen(Seite::AdminHarnesses),
            true,
        ),
        (
            "einstellungen-erlaubnisse-admin",
            Szene::Einstellungen(Seite::AdminErlaubnisse),
            true,
        ),
        (
            "einstellungen-aufsicht-admin",
            Szene::Einstellungen(Seite::AdminAufsicht),
            true,
        ),
    ]
}

/// Paints every picture of OF13 at 1280 by 800 points, light and dark, from the target state of the mock-up, and
/// writes them as `<name>-<hell|dunkel>.png` into `ordner`. Returns the files written.
///
/// # Errors
///
/// Every error of the file system.
pub fn bilder(ordner: &std::path::Path) -> std::io::Result<Vec<std::path::PathBuf>> {
    std::fs::create_dir_all(ordner)?;
    let mut aus = Vec::new();
    for (name, szene, admin) in szenen() {
        for (thema, dunkel) in [("hell", false), ("dunkel", true)] {
            let lw = bild_der_szene(&szene, admin, dunkel);
            let pfad = ordner.join(format!("{name}-{thema}.png"));
            std::fs::write(&pfad, lw.png())?;
            aus.push(pfad);
        }
    }
    Ok(aus)
}

/// One picture of OF13: the situation `szene` at 1280 by 800 points on the target state of the mock-up.
#[must_use]
pub fn bild_der_szene(szene: &Szene, admin: bool, dunkel: bool) -> bild::Leinwand {
    let ctx = egui::Context::default();
    einrichten(&ctx);
    let (mut f, griff) = mit_attrappe(Form::Ziel);
    griff.borrow_mut().admin_setzen(admin);
    // first frames take the stream and subscribe, then the situation
    let mut lw = bild::Leinwand::neu(1280, 800, egui::Color32::BLACK);
    bild::aufnehmen(&ctx, &mut f, &mut lw, 3, dunkel);
    f.szene(szene);
    bild::aufnehmen(&ctx, &mut f, &mut lw, 16, dunkel);
    lw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bold_cut_is_wider_than_the_regular_one() {
        let ctx = egui::Context::default();
        einrichten(&ctx);
        let mut breite = [0.0_f32; 2];
        let mut aus = ctx.run_ui(egui::RawInput::default(), |ui| {
            for (i, familie) in [FontFamily::Proportional, FontFamily::Name(FETT.into())]
                .into_iter()
                .enumerate()
            {
                let g = ui.painter().layout_no_wrap(
                    "Werkbank Sitzung".to_owned(),
                    FontId::new(14.0, familie),
                    egui::Color32::WHITE,
                );
                breite[i] = g.size().x;
            }
        });
        aus.textures_delta.clear();
        // Ubuntu Light of egui against Ubuntu at weight 700: the bold cut is loaded and its axis takes effect
        assert!(breite[1] > breite[0] * 1.05, "{breite:?}");
    }

    #[test]
    fn the_plain_part_of_the_settings_has_one_colour() {
        // the settings stand where the window puts them (between the title row and the foot of the sidebar); below the
        // groups of a page (the page "Programme und Modelle" reaches down to about 55 % of the height) and right of the
        // list of pages the window is one colour up to its straight edges (no dotted line from corner to corner, no
        // strokes along the edges); only the lower right corner is left out
        let voll = fenster::einstellungen_lage(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        ));
        let h = voll.height();
        let r = MASSE.radius_fenster;
        let rand = 2.0;
        let flaeche = egui::Rect::from_min_max(
            egui::pos2(
                voll.left() + MASSE.einstellungsleiste + rand,
                voll.top() + 0.6 * h,
            ),
            egui::pos2(voll.right() - rand, voll.bottom() - rand),
        );
        let ecke = egui::Rect::from_min_max(
            egui::pos2(voll.right() - r - rand, voll.bottom() - r - rand),
            voll.max,
        );
        for dunkel in [false, true] {
            let lw = bild_der_szene(&Szene::Einstellungen(Seite::Harnesses), false, dunkel);
            let grund = gestalt::Wahl::default().rollen(dunkel).grund;
            let soll = [grund.r(), grund.g(), grund.b()].map(|c| f32::from(c) / 255.0);
            let mut abweichend = Vec::new();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for y in flaeche.top() as usize..flaeche.bottom() as usize {
                for x in flaeche.left() as usize..flaeche.right() as usize {
                    #[allow(clippy::cast_precision_loss)]
                    let mitte = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let p = lw.pixel[y * lw.breite + x];
                    if !ecke.contains(mitte) && (0..3).any(|i| (p[i] - soll[i]).abs() > 0.5 / 255.0)
                    {
                        abweichend.push((x, y));
                    }
                }
            }
            assert!(
                abweichend.is_empty(),
                "dunkel {dunkel}: {} pixels differ, first {:?}",
                abweichend.len(),
                &abweichend[..abweichend.len().min(8)]
            );
        }
    }

    #[test]
    fn the_check_mark_has_a_glyph_in_every_family_of_the_window() {
        // A191: characters like ✓ are drawn; none of the fonts of egui has U+2713, the named fallback has it
        let ctx = egui::Context::default();
        einrichten(&ctx);
        // the fonts exist from the first pass on
        let mut aus = ctx.run_ui(egui::RawInput::default(), |_| {});
        aus.textures_delta.clear();
        for familie in [
            FontFamily::Proportional,
            FontFamily::Monospace,
            FontFamily::Name(FETT.into()),
        ] {
            let da = ctx.fonts_mut(|f| f.has_glyph(&FontId::new(13.0, familie.clone()), '✓'));
            assert!(da, "{familie:?}");
        }
        let ohne = egui::Context::default();
        ohne.set_fonts(egui::FontDefinitions::default());
        let mut aus = ohne.run_ui(egui::RawInput::default(), |_| {});
        aus.textures_delta.clear();
        let bei_egui =
            ohne.fonts_mut(|f| f.has_glyph(&FontId::new(13.0, FontFamily::Proportional), '✓'));
        assert!(
            !bei_egui,
            "egui has U+2713 itself now; the fallback may no longer be needed"
        );
    }

    #[test]
    fn the_fallback_stands_after_the_fonts_of_egui() {
        // only characters the fonts of egui lack change: the regular text keeps its font
        let d = schriften();
        let eigene = egui::FontDefinitions::default();
        for f in [FontFamily::Proportional, FontFamily::Monospace] {
            let mut soll = eigene.families[&f].clone();
            soll.push(RUECKFALL.to_owned());
            assert_eq!(d.families[&f], soll, "{f:?}");
        }
    }

    #[test]
    fn the_notice_names_the_font_and_its_licence() {
        assert!(NOTICE.contains("schriften/Ubuntu-wdth-wght.ttf"));
        assert!(NOTICE.contains("Ubuntu-font-1.0"));
        assert!(NOTICE.contains("UBUNTU FONT LICENCE Version 1.0"));
        assert!(NOTICE.contains("Copyright: 2010–2022 Canonical Ltd"));
    }
}

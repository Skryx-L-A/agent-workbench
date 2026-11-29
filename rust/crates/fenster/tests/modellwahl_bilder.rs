//! Pictures of the choice of model at the start (contract `dienst`, addendum „Modellwahl beim Start“; contract `modellwahl`,
//! section 4), painted without a window like the pictures of OF13: the fallback with its hint in the sidebar and in the window
//! "Sitzungen", the start form without a choosable model, and the normal start. The test measures that the hint is painted on
//! the third line of its row, that the start form without a model differs from the normal one, and that the locked button
//! "Starten" differs from the open one in colour and contrast in both themes. With
//! `FENSTER_BILDER=<ordner>` it also writes the pictures as `modellwahl-<lage>-<hell|dunkel>.png` for the acceptance by eye.

use std::collections::BTreeMap;

use egui::accesskit::{Node, NodeId};
use egui::{Color32, Pos2, RawInput, Rect, vec2};
use fenster::attrappe::{Form, Griff};
use fenster::bild::{self, Leinwand};
use fenster::fenster::Szene;
use fenster::gestalt::{MASSE, Wahl, kontrast};
use serde_json::{Value, json};

const BREITE: usize = 1280;
const HOEHE: usize = 800;

/// The field `modellwahl` at s-1 (the choice of the workbench) and s-3 (a fallback without it).
fn rueckfall(g: &Griff) {
    let mut g = g.borrow_mut();
    g.modellwahl(
        "s-1",
        json!({"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "werkbank"}),
    );
    g.modellwahl(
        "s-3",
        json!({"hinweis": "modellwahl.nicht_geprueft", "weg": "neutraler_effort"}),
    );
}

/// A route of `Startwahl` version 2 with its fixed model (`None`: none) and the efforts of `copilot`.
fn route(schluessel: &str, modell: Option<&str>) -> Value {
    json!({"schluessel": schluessel, "art": "cloud", "klasse": "intern", "modell": modell,
           "efforts": [{"harness": "copilot", "modell": modell.unwrap_or("auto"), "erlaubt": ["low", "medium"],
                        "vorgabe": "medium"}]})
}

/// The first route `cloud` ("+" empties the form, so the first route is chosen) has no model, and `Startwahl` carries no
/// list of choosable names.
fn kein_modell(g: &Griff) {
    g.borrow_mut().startwahl_routen(json!([
        route("cloud", None),
        route("lokal", Some("qwen3-coder"))
    ]));
}

/// One situation painted at 1280 by 800 points, with the tree of its last frame.
struct Bild {
    lw: Leinwand,
    baum: BTreeMap<NodeId, Node>,
}

fn malen(vorher: fn(&Griff), szene: &Szene, dunkel: bool) -> Bild {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    fenster::einrichten(&ctx);
    let (mut f, g) = fenster::mit_attrappe(Form::Ziel);
    vorher(&g);
    let mut lw = Leinwand::neu(BREITE, HOEHE, Color32::BLACK);
    // first frames take the stream, then the situation, as the pictures of OF13
    bild::aufnehmen(&ctx, &mut f, &mut lw, 3, dunkel);
    f.szene(szene);
    bild::aufnehmen(&ctx, &mut f, &mut lw, 16, dunkel);
    // one more frame of the same state for the places of the nodes
    #[allow(clippy::cast_precision_loss)]
    let eingabe = RawInput {
        screen_rect: Some(Rect::from_min_size(
            Pos2::ZERO,
            vec2(BREITE as f32, HOEHE as f32),
        )),
        time: Some(ctx.input(|i| i.time) + 0.05),
        system_theme: Some(if dunkel {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        }),
        ..RawInput::default()
    };
    let mut aus = ctx.run_ui(eingabe, |ui| f.zeichnen(ui));
    aus.textures_delta.clear();
    let baum = aus
        .platform_output
        .accesskit_update
        .map(|u| u.nodes.into_iter().collect())
        .unwrap_or_default();
    Bild { lw, baum }
}

impl Bild {
    /// The place of the node with the class or the id `klasse`.
    fn lage(&self, klasse: &str) -> Rect {
        let b = self
            .baum
            .values()
            .find(|n| n.class_name() == Some(klasse) || n.author_id() == Some(klasse))
            .and_then(Node::bounds)
            .unwrap_or_else(|| panic!("kein Knoten {klasse}"));
        #[allow(clippy::cast_possible_truncation)]
        Rect::from_min_max(
            Pos2::new(b.x0 as f32, b.y0 as f32),
            Pos2::new(b.x1 as f32, b.y1 as f32),
        )
    }

    /// The pixels in `r` that differ by more than a tenth from the pixel 4 points left of `r` in their line (the ground
    /// before the text): the ink of a text.
    fn tinte(&self, r: Rect) -> usize {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x0, x1, y0, y1) = (
            r.left() as usize,
            r.right() as usize,
            r.top() as usize,
            r.bottom() as usize,
        );
        let mut n = 0;
        for y in y0..y1.min(self.lw.hoehe) {
            let grund = self.lw.pixel[y * self.lw.breite + x0.saturating_sub(4)];
            for x in x0..x1.min(self.lw.breite) {
                let p = self.lw.pixel[y * self.lw.breite + x];
                if (0..3).any(|i| (p[i] - grund[i]).abs() > 0.1) {
                    n += 1;
                }
            }
        }
        n
    }

    /// The colour of the pixel at `x`, `y` (points; the canvas has one pixel per point).
    fn farbe(&self, x: f32, y: f32) -> Color32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let p = self.lw.pixel[y as usize * self.lw.breite + x as usize];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let k = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgb(k(p[0]), k(p[1]), k(p[2]))
    }

    /// The button "Starten": the colour of its surface (4 points inside its left edge, in the middle of its height, where no
    /// letter stands), of the ground 8 points left of it, and the strongest contrast of a pixel of the button against its
    /// surface (its ink).
    fn startknopf(&self) -> (Color32, Color32, f64) {
        let k = self.lage("sitzung-start");
        let flaeche = self.farbe(k.left() + 4.0, k.center().y);
        let grund = self.farbe(k.left() - 8.0, k.center().y);
        let mut tinte: f64 = 1.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        for y in (k.top() as usize + 2)..(k.bottom() as usize - 2) {
            for x in (k.left() as usize + 2)..(k.right() as usize - 2) {
                #[allow(clippy::cast_precision_loss)]
                let c = self.farbe(x as f32, y as f32);
                tinte = tinte.max(kontrast(c, flaeche));
            }
        }
        (flaeche, grund, tinte)
    }
}

/// How far the channels of `c` spread: 0 for a grey without a hue.
fn buntheit(c: Color32) -> u8 {
    let [r, g, b, _] = c.to_array();
    r.max(g).max(b) - r.min(g).min(b)
}

fn ohne(_: &Griff) {}

/// One situation of the pictures: its name, what the mock-up does before the first frame, and the situation of the window.
type Lage = (&'static str, fn(&Griff), Szene);

#[test]
fn the_pictures_of_the_choice_of_model_show_hint_lock_and_start() {
    let ordner = std::env::var_os("FENSTER_BILDER").map(std::path::PathBuf::from);
    if let Some(o) = &ordner {
        std::fs::create_dir_all(o).expect("Ordner der Bilder");
    }
    let lagen: [Lage; 4] = [
        ("rueckfall-leiste", rueckfall, Szene::OrchestratorZu),
        (
            "rueckfall-sitzungen",
            rueckfall,
            Szene::SitzungenGewaehlt("s-1".to_owned()),
        ),
        ("kein-modell", kein_modell, Szene::SitzungenLeer),
        ("normaler-start", ohne, Szene::SitzungenLeer),
    ];
    for dunkel in [false, true] {
        let mut bilder = Vec::new();
        for (name, vorher, szene) in &lagen {
            let b = malen(*vorher, szene, dunkel);
            if let Some(o) = &ordner {
                let thema = if dunkel { "dunkel" } else { "hell" };
                std::fs::write(o.join(format!("modellwahl-{name}-{thema}.png")), b.lw.png())
                    .expect("Bild schreiben");
            }
            bilder.push(b);
        }
        // the hint stands on the third line of the row of s-1, inside the row: 31 points below the top of the lines, which
        // stand in the middle of the row
        let zeile = bilder[0].lage("sitzung-s-1");
        assert!(
            (zeile.height() - (MASSE.sitzungszeile + MASSE.zeile_hinweis)).abs() < 1.5,
            "Höhe der Zeile {}",
            zeile.height()
        );
        let oben = zeile.top() + 0.5 + (zeile.height() - 1.0 - 45.0) / 2.0;
        let dritte = Rect::from_min_max(
            Pos2::new(zeile.left() + MASSE.innen + MASSE.zeile_text, oben + 33.0),
            Pos2::new(zeile.right() - 2.0 * MASSE.innen, oben + 44.0),
        );
        let t = bilder[0].tinte(dritte);
        assert!(
            t > 40,
            "dunkel {dunkel}: dritte Zeile ohne Schrift ({t} Pixel)"
        );
        // a row without the field has no third line: the row of s-2 keeps its height
        let ohne_feld = bilder[0].lage("sitzung-s-2");
        assert!((ohne_feld.height() - MASSE.sitzungszeile).abs() < 1.5);
        // the start form without a choosable model differs from the normal start in the row "Modell"
        let hinweis = bilder[2].lage("modell-hinweis");
        let zeile_modell = Rect::from_min_max(
            Pos2::new(hinweis.left(), hinweis.top() - 4.0),
            Pos2::new(hinweis.left() + 300.0, hinweis.bottom() + 4.0),
        );
        assert!(
            bilder[2].tinte(zeile_modell) > 40,
            "dunkel {dunkel}: Hinweis ohne Schrift"
        );
        assert!(
            bilder[2].lw.pixel != bilder[3].lw.pixel,
            "dunkel {dunkel}: ohne Modell wie mit Modell"
        );
        // "Starten": open with the accent surface and its ink; locked without a hue, its surface nearly the ground, while the
        // accent stands out from the ground, and its ink still legible but weaker than the ink of the open one
        let r = Wahl::default().rollen(dunkel);
        let (auf, auf_grund, auf_tinte) = bilder[3].startknopf();
        let (zu, zu_grund, zu_tinte) = bilder[2].startknopf();
        let marke = format!(
            "dunkel {dunkel}: offen {auf:?} auf {auf_grund:?} Tinte {auf_tinte:.2}, gesperrt {zu:?} auf {zu_grund:?} Tinte {zu_tinte:.2}"
        );
        assert_eq!(auf, r.akzent_flaeche, "{marke}");
        assert!(auf_tinte >= 4.5, "{marke}");
        assert!(kontrast(auf, auf_grund) >= 3.0, "{marke}");
        assert!(buntheit(zu) <= 4, "gesperrt mit Farbe: {marke}");
        assert!(buntheit(auf) >= 100, "{marke}");
        assert!(
            kontrast(zu, zu_grund) < 1.2,
            "gesperrt hebt sich ab: {marke}"
        );
        assert!(kontrast(zu, auf) >= 2.5, "{marke}");
        assert!(
            (2.0..auf_tinte).contains(&zu_tinte),
            "Tinte gesperrt: {marke}"
        );
    }
}

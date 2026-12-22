//! Routes and zones in the app window (gap L14; A46, A129; contract `seite`, Nachtrag "Routen und Zonen"): a blocked route stays
//! in the field „Route“ with status, reason and zone and cannot be chosen; the model carries `[Präfix] Modell (Route)`; the row of a
//! session names the zone of its route; a refusal of the service names zone, class and rule. The window runs on the mock-up
//! without a window and is driven over the accessibility tree of egui (AccessKit), like the runner of the window. The texts are
//! compared with the view core, from which the browser view takes the same words.
//!
//! With `FENSTER_BILDER=<ordner>` the test also writes the pictures as `routen-<lage>-<hell|dunkel>.png` for the acceptance by eye;
//! they carry the caption "Attrappe, Zielzustand".

use std::collections::BTreeMap;

use egui::accesskit::{Action, ActionRequest, Node, NodeId, Role, Toggled, TreeId};
use egui::{Color32, Event, Pos2, RawInput, Rect, vec2};
use fenster::attrappe::{Form, Griff};
use fenster::bild::{self, Leinwand};
use fenster::fenster::{Fenster, Szene};
use serde_json::{Value, json};

/// The size of the pictures, as in the pictures of OF13.
const BREITE: usize = 1280;
const HOEHE: usize = 800;

/// The refusal of the service for a start of a session of class `kundendaten` over the route `rp` of zone Z4 (A129).
const ZONENTEXT: &str =
    "Zone Z4 [PUBLIC] darf die Klasse kundendaten nicht sehen, Regel: nur öffentliche";

/// Three routes of `Startwahl` (version 3 fields): `rl` frei in Z1, `r2` gesperrt with a reason in Z4, `rp` frei in Z4, and
/// `re` in evaluation without a zone. The blocked one comes first, so the form must skip it.
fn routen() -> Value {
    json!([
        {"schluessel": "r2", "art": "cloud", "klasse": "intern", "modell": "gpt-x", "status": "gesperrt",
         "grund": "Vertrag in Prüfung", "zone": {"name": "Z4", "praefix": "PUBLIC"}, "waehlbar": false},
        {"schluessel": "rl", "art": "lokal", "klasse": "kundendaten", "modell": "qwen3-coder", "status": "frei",
         "grund": null, "zone": {"name": "Z1", "praefix": "LOCAL"}, "waehlbar": true},
        {"schluessel": "rp", "art": "cloud", "klasse": "intern", "modell": "sonnet", "status": "frei", "grund": null,
         "zone": {"name": "Z4", "praefix": "PUBLIC"}, "waehlbar": true},
        {"schluessel": "re", "art": "cloud", "klasse": "intern", "modell": "grok", "status": "evaluierung",
         "grund": "nur Evaluierung", "zone": null, "waehlbar": false}
    ])
}

/// The mock-up with the routes, the refusal over `rp` and the zones of s-1 and s-2.
fn lage(g: &Griff) {
    g.borrow_mut().routenlage(
        routen(),
        vec![(
            "rp".to_owned(),
            json!({"grund": "zone_klasse", "code": "zone_klasse", "text": ZONENTEXT}),
        )],
        &[
            ("s-1", json!({"name": "Z1", "praefix": "LOCAL"})),
            ("s-2", json!({"name": "Z4", "praefix": "PUBLIC"})),
        ],
    );
}

/// The texts of the field „Route“ as the view core makes them for both views (`ansicht::start::Startform`).
fn texte_des_kerns() -> Vec<(String, bool)> {
    let mut f = ansicht::start::Startform::default();
    f.startwahl(&json!({"fassung": 3, "harness": [{"name": "copilot"}], "routen": routen(), "kunden": [null]}));
    f.route
        .eintraege
        .iter()
        .map(|e| (e.text.clone(), f.waehlbar(&e.wert)))
        .collect()
}

/// One run of the window on the mock-up.
struct Lauf {
    ctx: egui::Context,
    f: Fenster,
    g: Griff,
    zeit: f64,
    baum: BTreeMap<NodeId, Node>,
    /// The canvas gets every texture from the first frame on, so the font atlas is complete in both themes.
    lw: Leinwand,
}

impl Lauf {
    fn neu(vorher: fn(&Griff)) -> Lauf {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        fenster::einrichten(&ctx);
        let (mut f, g) = fenster::mit_attrappe(Form::Ziel);
        f.system_dunkel = Some(true);
        vorher(&g);
        let mut l = Lauf {
            ctx,
            f,
            g,
            zeit: 0.0,
            baum: BTreeMap::new(),
            lw: Leinwand::neu(BREITE, HOEHE, Color32::BLACK),
        };
        l.bilder(3);
        l
    }

    fn bild(&mut self, events: Vec<Event>) {
        self.zeit += 0.05;
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
            time: Some(self.zeit),
            focused: true,
            events,
            ..RawInput::default()
        };
        let f = &mut self.f;
        let mut aus = self.ctx.run_ui(eingabe, |ui| f.zeichnen(ui));
        self.lw.texturen(&aus.textures_delta);
        aus.textures_delta.clear();
        if let Some(u) = aus.platform_output.accesskit_update {
            self.baum = u.nodes.into_iter().collect();
        }
    }

    fn bilder(&mut self, n: usize) {
        for _ in 0..n {
            self.bild(Vec::new());
        }
    }

    fn szene(&mut self, s: &Szene) {
        self.f.szene(s);
        self.bilder(4);
    }

    fn knoten(&self, passt: impl Fn(&Node) -> bool) -> Option<NodeId> {
        self.baum.iter().find(|(_, n)| passt(n)).map(|(id, _)| *id)
    }

    fn mit_kennung(&self, k: &str) -> Option<NodeId> {
        self.knoten(|n| n.author_id() == Some(k) || n.class_name() == Some(k))
    }

    fn aktion(&mut self, ziel: Option<NodeId>, action: Action, was: &str) {
        let id = ziel.unwrap_or_else(|| panic!("kein Knoten für {was}"));
        self.bild(vec![Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: id,
            data: None,
        })]);
        self.bilder(2);
    }

    fn klick(&mut self, ziel: Option<NodeId>, was: &str) {
        self.aktion(ziel, Action::Click, was);
    }

    /// Types a working folder into the field „Arbeitsordner“, as a person would; without one the mock-up refuses every start.
    fn ordner(&mut self) {
        self.aktion(
            self.mit_kennung("arbeitsordner-eingabe"),
            Action::Focus,
            "Arbeitsordner",
        );
        self.bild(vec![Event::Text("/heim/beispiel/projekt".into())]);
        self.bilder(2);
    }

    /// Every node in the order of the tree (depth first from the roots), as the runner of the window walks it.
    fn reihe(&self) -> Vec<NodeId> {
        let kinder: std::collections::BTreeSet<NodeId> = self
            .baum
            .values()
            .flat_map(|n| n.children().iter().copied())
            .collect();
        let mut stapel: Vec<NodeId> = self
            .baum
            .keys()
            .filter(|id| !kinder.contains(id))
            .rev()
            .copied()
            .collect();
        let mut aus = Vec::new();
        while let Some(id) = stapel.pop() {
            aus.push(id);
            if let Some(n) = self.baum.get(&id) {
                stapel.extend(n.children().iter().rev().copied());
            }
        }
        aus
    }

    /// The entries of the open drop-down `kennung` in their order: label, locked, chosen.
    fn eintraege(&self, kennung: &str) -> Vec<(String, bool, bool)> {
        self.reihe()
            .into_iter()
            .filter_map(|id| self.baum.get(&id))
            .filter(|n| n.author_id() == Some(kennung) && n.role() != Role::ComboBox)
            .map(|n| {
                (
                    n.label().unwrap_or_default().to_owned(),
                    n.is_disabled(),
                    n.toggled() == Some(Toggled::True),
                )
            })
            .collect()
    }

    fn feld(&self, kennung: &str) -> Option<NodeId> {
        self.knoten(|n| n.author_id() == Some(kennung) && n.role() == Role::ComboBox)
    }

    /// Opens the drop-down `kennung` (at most two clicks, as the runner of the window measured) and returns its entries.
    fn oeffnen(&mut self, kennung: &str) -> Vec<(String, bool, bool)> {
        for _ in 0..2 {
            if self.eintraege(kennung).is_empty() {
                self.klick(self.feld(kennung), kennung);
            }
        }
        self.eintraege(kennung)
    }

    /// Closes the drop-down `kennung` again with a click on the field.
    fn schliessen(&mut self, kennung: &str) {
        if !self.eintraege(kennung).is_empty() {
            self.klick(self.feld(kennung), kennung);
        }
    }

    fn eintrag(&self, kennung: &str, text: &str) -> Option<NodeId> {
        self.knoten(|n| {
            n.author_id() == Some(kennung) && n.role() != Role::ComboBox && n.label() == Some(text)
        })
    }

    fn starts(&self) -> Vec<Value> {
        self.g
            .borrow()
            .ereignisse
            .iter()
            .filter(|e| e.get("art").and_then(Value::as_str) == Some("Starten"))
            .cloned()
            .collect()
    }

    fn label(&self, k: &str) -> String {
        self.mit_kennung(k)
            .and_then(|id| self.baum.get(&id))
            .and_then(|n| n.value().or(n.label()).map(str::to_owned))
            .unwrap_or_default()
    }

    fn malen(&mut self, dunkel: bool) -> Leinwand {
        bild::aufnehmen(&self.ctx, &mut self.f, &mut self.lw, 3, dunkel);
        std::mem::replace(&mut self.lw, Leinwand::neu(BREITE, HOEHE, Color32::BLACK))
    }
}

/// A46, rot vor grün: the blocked route stands in the field „Route“ with status, reason and zone, locked; a click on it changes
/// nothing; the start goes over the open route. The texts are those of the view core, the same in the browser view.
#[test]
fn a_blocked_route_stays_visible_and_cannot_be_chosen() {
    let mut l = Lauf::neu(lage);
    l.szene(&Szene::SitzungenLeer);
    let im_fenster: Vec<(String, bool)> = l
        .oeffnen("route-wahl")
        .into_iter()
        .map(|(t, zu, _)| (t, zu))
        .collect();
    assert_eq!(
        im_fenster,
        texte_des_kerns()
            .into_iter()
            .map(|(t, frei)| (t, !frei))
            .collect::<Vec<_>>(),
        "Fenster und Kern (Browser) zeigen dieselben Zeilen"
    );
    assert_eq!(
        im_fenster,
        [
            (
                "r2 · gesperrt · Vertrag in Prüfung · Zone Z4 [PUBLIC]".to_owned(),
                true
            ),
            ("rl · Zone Z1 [LOCAL]".to_owned(), false),
            ("rp · Zone Z4 [PUBLIC]".to_owned(), false),
            ("re · in Evaluierung · nur Evaluierung".to_owned(), true),
        ]
    );
    let gewaehlt = |e: &[(String, bool, bool)]| {
        e.iter()
            .filter(|(_, _, ja)| *ja)
            .map(|(t, ..)| t.clone())
            .collect::<Vec<_>>()
    };
    // the first route is blocked: the form stands on the first waehlbar one
    assert_eq!(
        gewaehlt(&l.eintraege("route-wahl")),
        ["rl · Zone Z1 [LOCAL]"]
    );
    // a click on the blocked route chooses nothing
    l.klick(
        l.eintrag(
            "route-wahl",
            "r2 · gesperrt · Vertrag in Prüfung · Zone Z4 [PUBLIC]",
        ),
        "r2",
    );
    assert_eq!(gewaehlt(&l.oeffnen("route-wahl")), ["rl · Zone Z1 [LOCAL]"]);
    l.schliessen("route-wahl");
    // A129: the model carries prefix and route
    assert_eq!(
        gewaehlt(&l.oeffnen("modell-wahl")),
        ["[LOCAL] qwen3-coder (rl)"]
    );
    l.schliessen("modell-wahl");
    // the start goes over the open route, never over the blocked one
    l.ordner();
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    let s = l.starts();
    assert_eq!(s.len(), 1, "{s:?}");
    assert_eq!(
        (
            s[0]["start"]["route"].as_str(),
            s[0]["start"]["modell"].as_str()
        ),
        (Some("rl"), Some("qwen3-coder"))
    );
}

/// A129: a start the service refuses shows its text with zone, class and rule; the rows of the sessions name their zone.
#[test]
fn the_refusal_names_zone_class_and_rule_and_the_rows_name_the_zone() {
    let mut l = Lauf::neu(lage);
    let zeile = |l: &Lauf, id: &str| {
        l.mit_kennung(&format!("sitzung-{id}"))
            .and_then(|n| l.baum.get(&n))
            .and_then(Node::label)
            .unwrap_or_default()
            .to_owned()
    };
    assert!(
        zeile(&l, "s-1").contains("Zone Z1 [LOCAL]"),
        "{}",
        zeile(&l, "s-1")
    );
    assert!(
        zeile(&l, "s-2").contains("Zone Z4 [PUBLIC]"),
        "{}",
        zeile(&l, "s-2")
    );
    l.szene(&Szene::SitzungenLeer);
    l.oeffnen("route-wahl");
    l.klick(l.eintrag("route-wahl", "rp · Zone Z4 [PUBLIC]"), "rp");
    l.ordner();
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    assert_eq!(l.starts().len(), 1);
    assert_eq!(l.starts()[0]["start"]["route"], "rp");
    assert_eq!(l.label("fehler-text"), ZONENTEXT);
    assert_eq!(l.label("fehler-code"), "zone_klasse");
}

/// The identifier of a node as `Lauf::mit_kennung` reads it: the author id, else the class name. The rows of the sessions carry B10.
fn zeilenkennung(n: &Node) -> Option<&str> {
    n.author_id().or(n.class_name())
}

/// A46, A129 with the contract form of the start (contract `dienst`, `starten_form`): the window sends the start of a route in
/// the zone Z4 as `{"art": "Starten", "start": {…route, modell…}, "kennung": …}` and nothing else on the top level; the mock-up
/// takes exactly that form, starts the session over the open route, and the row of the new session names the zone of its route.
#[test]
fn a_start_over_a_route_with_a_zone_goes_out_in_the_hull_and_the_row_names_the_zone() {
    fn ohne_ablehnung(g: &Griff) {
        g.borrow_mut().routenlage(routen(), Vec::new(), &[]);
    }
    let mut l = Lauf::neu(ohne_ablehnung);
    let zone = "Zone Z4 [PUBLIC]";
    let zeilen_mit_zone = |l: &Lauf| {
        l.baum
            .values()
            .filter(|n| {
                zeilenkennung(n) == Some("B10") && n.label().is_some_and(|t| t.contains(zone))
            })
            .count()
    };
    assert_eq!(zeilen_mit_zone(&l), 0, "vorher keine Zeile mit Zone");
    // the form of a new session over the button of the sidebar; the list of the mock-up stays
    l.klick(l.mit_kennung("B08"), "B08");
    l.oeffnen("route-wahl");
    l.klick(l.eintrag("route-wahl", "rp · Zone Z4 [PUBLIC]"), "rp");
    l.ordner();
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    let s = l.starts();
    assert_eq!(s.len(), 1, "{s:?}");
    let oben: std::collections::BTreeSet<&str> = s[0]
        .as_object()
        .expect("Objekt")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        oben,
        std::collections::BTreeSet::from(["art", "kennung", "start"]),
        "{}",
        s[0]
    );
    assert_eq!(s[0]["start"]["route"], "rp", "{}", s[0]);
    assert!(
        s[0]["start"].get("art").is_none() && s[0]["start"].get("kennung").is_none(),
        "{}",
        s[0]
    );
    assert!(s[0]["kennung"].as_str().is_some_and(|k| !k.is_empty()));
    // no refusal, and a session of the zone stands in the list
    assert_eq!(l.label("fehler-code"), "", "keine Ablehnung");
    l.bilder(3);
    let zeilen: Vec<(String, String)> = l
        .baum
        .values()
        .filter(|n| zeilenkennung(n) == Some("B10"))
        .map(|n| {
            (
                zeilenkennung(n).unwrap_or_default().to_owned(),
                n.label().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        zeilen_mit_zone(&l),
        1,
        "genau die neue Sitzung nennt die Zone: {zeilen:?}"
    );
}

/// One picture: its name and what happens after the mock-up is ready.
type Bildlage = (&'static str, fn(&mut Lauf));

fn formular(l: &mut Lauf) {
    l.szene(&Szene::SitzungenLeer);
}

fn wahl_offen(l: &mut Lauf) {
    l.szene(&Szene::SitzungenLeer);
    l.oeffnen("route-wahl");
}

fn ablehnung(l: &mut Lauf) {
    l.szene(&Szene::SitzungenLeer);
    l.oeffnen("route-wahl");
    l.klick(l.eintrag("route-wahl", "rp · Zone Z4 [PUBLIC]"), "rp");
    l.ordner();
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
}

fn leiste(l: &mut Lauf) {
    l.szene(&Szene::OrchestratorZu);
}

/// The pictures of the acceptance by eye, light and dark; the start form with the field open differs from the closed one, and
/// the refusal differs from the form.
#[test]
fn the_pictures_of_routes_and_zones() {
    let ordner = std::env::var_os("FENSTER_BILDER").map(std::path::PathBuf::from);
    if let Some(o) = &ordner {
        std::fs::create_dir_all(o).expect("Ordner der Bilder");
    }
    let lagen: [Bildlage; 4] = [
        ("formular", formular),
        ("wahl-offen", wahl_offen),
        ("ablehnung", ablehnung),
        ("leiste", leiste),
    ];
    for dunkel in [false, true] {
        let mut bilder = Vec::new();
        for (name, tun) in &lagen {
            let mut l = Lauf::neu(lage);
            tun(&mut l);
            let lw = l.malen(dunkel);
            if let Some(o) = &ordner {
                let thema = if dunkel { "dunkel" } else { "hell" };
                std::fs::write(o.join(format!("routen-{name}-{thema}.png")), lw.png())
                    .expect("Bild schreiben");
            }
            bilder.push(lw);
        }
        assert!(
            bilder[0].pixel != bilder[1].pixel,
            "dunkel {dunkel}: offen wie zu"
        );
        assert!(
            bilder[0].pixel != bilder[2].pixel,
            "dunkel {dunkel}: Ablehnung wie Formular"
        );
    }
}

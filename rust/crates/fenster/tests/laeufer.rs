//! The runner of the window (contract `seite`, part surface, OF14, means of checking): it drives the window without a
//! window over the accessibility tree of egui (AccessKit) and synthetic keys, counts the element ids `Bnn` against
//! section 2 of the contract and reports missing and surplus ones.
//!
//! With `FENSTER_BERICHT=<datei>` it writes the table per operating path of scope P (connected, mock-up only with its gap,
//! missing with the reason) as Markdown.

use std::collections::{BTreeMap, BTreeSet};

use egui::accesskit::{Action, ActionRequest, Node, NodeId, Role, Toggled, TreeId};
use egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};
use fenster::attrappe::{Form, Griff};
use fenster::bedienwege::{self, BEDIENWEGE, FEHLT, Luecken, Umfang};
use fenster::fenster::Fenster;
use serde_json::{Value, json};

/// One run of the window on a mock-up.
struct Lauf {
    ctx: egui::Context,
    f: Fenster,
    g: Griff,
    zeit: f64,
    baum: BTreeMap<NodeId, Node>,
    fokus: Option<NodeId>,
    gesehen: BTreeSet<String>,
    verboten: Vec<String>,
    /// Ids Bnn on nodes the platform adapters of AccessKit drop (generic container, text run, hidden).
    unsichtbar: BTreeSet<String>,
    /// The commands to the viewport of the last frame (paste request, close).
    befehle: Vec<egui::ViewportCommand>,
}

impl Lauf {
    fn neu(form: Form, vorher: impl FnOnce(&Griff)) -> Lauf {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        fenster::einrichten(&ctx);
        let (mut f, g) = fenster::mit_attrappe(form);
        f.system_dunkel = Some(true);
        vorher(&g);
        let mut l = Lauf {
            ctx,
            f,
            g,
            zeit: 0.0,
            baum: BTreeMap::new(),
            fokus: None,
            gesehen: BTreeSet::new(),
            verboten: Vec::new(),
            unsichtbar: BTreeSet::new(),
            befehle: Vec::new(),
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
        aus.textures_delta.clear();
        self.befehle = aus
            .viewport_output
            .values()
            .flat_map(|v| v.commands.iter().cloned())
            .collect();
        if let Some(u) = aus.platform_output.accesskit_update {
            self.baum = u.nodes.into_iter().collect();
            self.fokus = Some(u.focus);
        }
        for n in self.baum.values() {
            if let Some(a) = n.author_id()
                && a.len() == 3
                && a.starts_with('B')
            {
                // accesskit_consumer (filters.rs, common_filter) excludes these nodes from AT-SPI and UI Automation
                if matches!(n.role(), Role::GenericContainer | Role::TextRun) || n.is_hidden() {
                    self.unsichtbar.insert(a.to_owned());
                }
                match bedienwege::finde(a) {
                    Some(b) if b.umfang == Umfang::P => {
                        self.gesehen.insert(a.to_owned());
                    }
                    _ => self.verboten.push(a.to_owned()),
                }
            }
        }
        // under macOS B75 is the menu bar of the system: built from the same list, outside the tree of egui
        if cfg!(target_os = "macos") && !self.f.anwendungsmenue().is_empty() {
            self.gesehen.insert("B75".to_owned());
        }
    }

    fn bilder(&mut self, n: usize) {
        for _ in 0..n {
            self.bild(Vec::new());
        }
    }

    fn knoten(&self, passt: impl Fn(&Node) -> bool) -> Option<NodeId> {
        self.baum.iter().find(|(_, n)| passt(n)).map(|(id, _)| *id)
    }

    fn mit_kennung(&self, k: &str) -> Option<NodeId> {
        self.knoten(|n| n.author_id() == Some(k) || n.class_name() == Some(k))
    }

    fn mit_name(&self, rolle: Role, name: &str) -> Option<NodeId> {
        self.knoten(|n| n.role() == rolle && n.label().is_some_and(|l| l.contains(name)))
    }

    fn aktion(&mut self, ziel: Option<NodeId>, action: Action, was: &str) {
        let Some(id) = ziel else {
            panic!("kein Knoten für {was}");
        };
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

    fn taste(&mut self, key: Key, modifiers: Modifiers) {
        self.bild(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
        self.bilder(1);
    }

    /// Every node in the order of the tree (depth first from the roots).
    fn reihe(&self) -> Vec<NodeId> {
        let kinder: BTreeSet<NodeId> = self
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

    fn fokus_kennung(&self) -> Option<String> {
        let n = self.baum.get(&self.fokus?)?;
        n.author_id()
            .map(str::to_owned)
            .or_else(|| n.class_name().map(str::to_owned))
            .or_else(|| n.label().map(str::to_owned))
    }

    fn ereignisse(&self) -> Vec<Value> {
        self.g.borrow().ereignisse.clone()
    }
}

/// Section 2 of the contract file: number, scope, gaps and base form per row.
fn abschnitt_2() -> Vec<(String, String, Vec<u8>, bool)> {
    let pfad = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/seite/OBERFLAECHE.md"
    );
    let text = std::fs::read_to_string(pfad).expect("OBERFLAECHE.md lesbar");
    let start = text.find("## 2. Bedienwege").expect("Abschnitt 2");
    let ende = text[start..].find("Zählung").expect("Zählung") + start;
    text[start..ende]
        .lines()
        .filter(|z| z.starts_with("| B"))
        .map(|z| {
            let teile: Vec<&str> = z.split('|').map(str::trim).collect();
            let luecken = teile[5]
                .split(',')
                .filter_map(|l| l.trim().strip_prefix('L').and_then(|n| n.parse().ok()))
                .collect();
            (
                teile[1].to_owned(),
                teile[3].to_owned(),
                luecken,
                teile[6] == "ja",
            )
        })
        .collect()
}

#[test]
fn the_table_of_the_window_equals_section_2() {
    let spec = abschnitt_2();
    assert_eq!(spec.len(), 71, "Abschnitt 2 hat 71 Bedienwege");
    let tabelle: Vec<(String, String, Vec<u8>, bool)> = BEDIENWEGE
        .iter()
        .map(|b| {
            let u = match b.umfang {
                Umfang::P => "P",
                Umfang::N => "N",
                Umfang::E => "E",
            };
            (
                b.nr.to_owned(),
                u.to_owned(),
                b.luecken.to_vec(),
                b.grundform,
            )
        })
        .collect();
    assert_eq!(tabelle, spec);
}

/// Drives the target state through every situation of section 2 and returns the run.
fn ziel_abfahren() -> Lauf {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    // inspector: open, tab Freigaben (default), then Ordner
    l.klick(l.mit_kennung("B04"), "B04");
    l.klick(l.mit_name(Role::Tab, "Ordner"), "Reiter Ordner");
    l.klick(l.mit_name(Role::Tab, "Freigaben"), "Reiter Freigaben");
    // the view "Worker" with more workers than one tile form holds
    l.klick(
        l.mit_name(Role::Button, "Worker")
            .or_else(|| l.knoten(|n| n.label() == Some("Worker"))),
        "Worker",
    );
    l.klick(l.mit_kennung("B26"), "B26");
    assert!(l.mit_kennung("B29").is_some(), "Worker-Liste offen");
    l.taste(Key::Escape, Modifiers::NONE);
    assert!(
        l.mit_kennung("B29").is_none(),
        "Escape schließt die Worker-Liste (B76)"
    );
    l.klick(
        l.knoten(|n| n.label() == Some("Orchestrator")),
        "Orchestrator",
    );
    // the menu of a crashed session: focus the row, Shift+F10
    l.aktion(l.mit_kennung("sitzung-s-4"), Action::Focus, "Zeile s-4");
    l.taste(Key::F10, Modifiers::SHIFT);
    assert!(l.mit_kennung("B17").is_some(), "Menü mit Wiederbeleben");
    assert!(
        l.mit_kennung("B81").is_none() && l.mit_kennung("B82").is_none(),
        "kein Pausieren und kein Abschalten bei beendeter Sitzung"
    );
    l.taste(Key::Escape, Modifiers::NONE);
    // the menu of a running session: „Pausieren“ and „Abschalten“ (E10, E11)
    l.aktion(l.mit_kennung("sitzung-s-1"), Action::Focus, "Zeile s-1");
    l.taste(Key::F10, Modifiers::SHIFT);
    assert!(
        l.mit_kennung("B81").is_some() && l.mit_kennung("B82").is_some(),
        "Menü mit Pausieren und Abschalten"
    );
    menue_neben_der_zeile(&l, "sitzung-s-1");
    l.taste(Key::Escape, Modifiers::NONE);
    // the window "Sitzungen": open over "+", start without a folder gives the rejection
    l.klick(l.mit_kennung("B08"), "B08");
    assert_eq!(
        l.fokus_kennung().as_deref(),
        Some("name-eingabe"),
        "Fokus im Feld Name (SE2 Punkt 2)"
    );
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    assert!(
        l.mit_kennung("B71").is_some(),
        "Meldung bei abgelehntem Start"
    );
    l.taste(Key::Escape, Modifiers::NONE);
    l.bilder(1);
    assert!(
        l.mit_kennung("B68").is_none(),
        "Escape schließt das Fenster Sitzungen"
    );
    assert_eq!(
        l.fokus_kennung().as_deref(),
        Some("B08"),
        "Fokus zurück auf +"
    );
    // settings as a user, then as an admin
    l.klick(l.mit_kennung("B23"), "B23");
    l.g.borrow_mut().admin_setzen(true);
    l.bilder(2);
    l.taste(Key::Escape, Modifiers::NONE);
    // a dialog, a note, the end of the stream
    l.g.borrow_mut().dialog("s-1");
    l.g.borrow_mut().hinweis("s-1");
    l.bilder(2);
    l.g.borrow_mut().trennen();
    l.bilder(2);
    let mut leer = Lauf::neu(Form::Ziel, |g| g.borrow_mut().nur_beendete());
    leer.bilder(1);
    l.gesehen.extend(leer.gesehen);
    l.verboten.extend(leer.verboten);
    l
}

fn heute_abfahren() -> Lauf {
    let mut l = Lauf::neu(Form::Heute, |_| {});
    // the base forms of section 2 show before their gaps (OF8 point 3): inspector with the requests of today
    l.klick(l.mit_kennung("B04"), "B04");
    assert!(l.mit_kennung("B56").is_some(), "Freigaben in Grundform");
    // the menu of a session row: closing works today, the paths of L3 stay away
    l.aktion(l.mit_kennung("sitzung-s-1"), Action::Focus, "Zeile s-1");
    l.taste(Key::F10, Modifiers::SHIFT);
    assert!(l.mit_kennung("B15").is_some(), "Menü mit Sitzung schließen");
    assert!(l.mit_kennung("B12").is_none(), "Namen ändern braucht L3");
    l.taste(Key::Escape, Modifiers::NONE);
    // starting and choosing: the window "Sitzungen" without the fields of L10
    l.klick(l.mit_kennung("B08"), "B08");
    assert!(
        l.mit_kennung("B68").is_some(),
        "Fenster Sitzungen in Grundform"
    );
    assert!(l.mit_kennung("name-eingabe").is_none(), "Name braucht L10");
    assert!(l.mit_kennung("effort-wahl").is_none(), "Effort braucht L10");
    assert!(l.mit_kennung("modell-wahl").is_some(), "Modell beim Start");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    assert!(
        l.mit_kennung("B71").is_some(),
        "Meldung bei abgelehntem Start"
    );
    l.taste(Key::Escape, Modifiers::NONE);
    // the settings: only the look of this device
    l.klick(l.mit_kennung("B23"), "B23");
    assert!(l.mit_kennung("B77").is_some(), "Farbwahl in Grundform");
    assert!(l.mit_kennung("B78").is_none(), "Admin braucht L4");
    l.bilder(2);
    l.taste(Key::Escape, Modifiers::NONE);
    l.g.borrow_mut().dialog("s-1");
    l.g.borrow_mut().hinweis("s-1");
    l.bilder(2);
    l.g.borrow_mut().trennen();
    l.bilder(2);
    let leer = Lauf::neu(Form::Heute, |g| g.borrow_mut().nur_beendete());
    l.gesehen.extend(leer.gesehen);
    l.verboten.extend(leer.verboten);
    l.unsichtbar.extend(leer.unsichtbar);
    l
}

fn abgleich(gesehen: &BTreeSet<String>, soll: &[&str]) -> (Vec<String>, Vec<String>) {
    let soll: BTreeSet<String> = soll.iter().map(|s| (*s).to_owned()).collect();
    (
        soll.difference(gesehen).cloned().collect(),
        gesehen.difference(&soll).cloned().collect(),
    )
}

#[test]
fn the_target_state_shows_every_built_pilot_path_and_nothing_else() {
    let l = ziel_abfahren();
    let (fehlend, ueberzaehlig) = abgleich(&l.gesehen, &bedienwege::alle_sichtbaren(Luecken::ALLE));
    assert!(
        l.unsichtbar.is_empty(),
        "Kennungen auf Knoten, die AT-SPI und UI Automation nicht zeigen: {:?}",
        l.unsichtbar
    );
    assert!(
        l.verboten.is_empty(),
        "Kennungen mit Umfang N oder E im Baum: {:?}",
        l.verboten
    );
    assert!(
        fehlend.is_empty() && ueberzaehlig.is_empty(),
        "fehlend {fehlend:?}, überzählig {ueberzaehlig:?}"
    );
}

#[test]
fn today_the_paths_without_a_gap_and_the_base_forms_show() {
    let l = heute_abfahren();
    let (fehlend, ueberzaehlig) =
        abgleich(&l.gesehen, &bedienwege::alle_sichtbaren(Luecken::KEINE));
    assert!(
        l.unsichtbar.is_empty(),
        "Kennungen auf Knoten, die AT-SPI und UI Automation nicht zeigen: {:?}",
        l.unsichtbar
    );
    assert!(
        l.verboten.is_empty(),
        "Kennungen mit Umfang N oder E im Baum: {:?}",
        l.verboten
    );
    assert!(
        fehlend.is_empty() && ueberzaehlig.is_empty(),
        "fehlend {fehlend:?}, überzählig {ueberzaehlig:?}"
    );
}

#[test]
fn the_report_per_operating_path() {
    let ziel = ziel_abfahren();
    let heute = heute_abfahren();
    let mut zeilen = vec![
        "| Nr | Bedienweg | Ergebnis | Grund |".to_owned(),
        "|---|---|---|---|".to_owned(),
    ];
    let mut zahl = BTreeMap::new();
    for b in BEDIENWEGE.iter().filter(|b| b.umfang == Umfang::P) {
        let (stand, grund) = if let Some((_, g)) = FEHLT.iter().find(|(n, _)| *n == b.nr) {
            ("fehlt", (*g).to_owned())
        } else if heute.gesehen.contains(b.nr) && b.grundform && b.luecken.iter().any(|l| *l != 8) {
            let l: Vec<String> = b
                .luecken
                .iter()
                .filter(|l| **l != 8)
                .map(|l| format!("L{l}"))
                .collect();
            (
                "angebunden in Grundform",
                format!(
                    "ohne die Teile aus {}; L11 fehlt allen Bedienwegen des Fensters",
                    l.join(", ")
                ),
            )
        } else if heute.gesehen.contains(b.nr) {
            (
                "angebunden",
                "ohne Lücke; L11 fehlt allen Bedienwegen des Fensters".to_owned(),
            )
        } else if ziel.gesehen.contains(b.nr) {
            let l: Vec<String> = b
                .luecken
                .iter()
                .filter(|l| **l != 8)
                .map(|l| format!("L{l}"))
                .collect();
            let g = if l.is_empty() {
                let t: Vec<String> = bedienwege::traeger(b.nr)
                    .iter()
                    .map(|t| {
                        let tl: Vec<String> = bedienwege::finde(t)
                            .map(|x| {
                                x.luecken
                                    .iter()
                                    .filter(|l| **l != 8)
                                    .map(|l| format!("L{l}"))
                                    .collect()
                            })
                            .unwrap_or_default();
                        format!(
                            "{t} ({})",
                            if tl.is_empty() {
                                "über Träger".to_owned()
                            } else {
                                tl.join(", ")
                            }
                        )
                    })
                    .collect();
                format!("liegt in {}", t.join(" oder "))
            } else {
                l.join(", ")
            };
            ("nur Attrappe", g)
        } else {
            ("fehlt", "im Lauf nicht gesehen".to_owned())
        };
        *zahl.entry(stand).or_insert(0) += 1;
        zeilen.push(format!("| {} | {} | {stand} | {grund} |", b.nr, b.name));
    }
    zeilen.push(String::new());
    zeilen.push(format!("Zählung: {zahl:?}"));
    if let Some(p) = std::env::var_os("FENSTER_BERICHT") {
        std::fs::write(p, zeilen.join("\n")).expect("Bericht schreibbar");
    }
    assert_eq!(zahl.values().sum::<i32>(), 49);
}

#[test]
fn keys_in_the_terminal_go_out_as_events_of_the_view() {
    let mut l = Lauf::neu(Form::Heute, |_| {});
    l.aktion(l.mit_kennung("B35"), Action::Focus, "Terminal");
    assert_eq!(l.fokus_kennung().as_deref(), Some("B35"));
    let vorher = l.ereignisse().len();
    l.bild(vec![Event::Text("ä".into())]);
    l.bild(vec![Event::Ime(egui::ImeEvent::Commit("ê".into()))]);
    l.taste(Key::Enter, Modifiers::SHIFT);
    l.taste(Key::C, Modifiers::CTRL);
    l.taste(Key::Escape, Modifiers::NONE);
    l.taste(Key::Tab, Modifiers::NONE);
    l.bild(vec![Event::Paste("zwei\nZeilen".into())]);
    let neu: Vec<Value> = l.ereignisse()[vorher..]
        .iter()
        .filter(|e| e["art"] != "Groesse" && e["art"] != "Abo")
        .cloned()
        .collect();
    assert_eq!(
        neu,
        vec![
            json!({"art": "Text", "sitzung": "s-1", "text": "ä"}),
            json!({"art": "Text", "sitzung": "s-1", "text": "ê"}),
            json!({"art": "Taste", "sitzung": "s-1", "taste": "Enter", "umschalter": ["umschalt"]}),
            json!({"art": "Taste", "sitzung": "s-1", "taste": "c", "umschalter": ["strg"]}),
            json!({"art": "Taste", "sitzung": "s-1", "taste": "Escape", "umschalter": []}),
            json!({"art": "Taste", "sitzung": "s-1", "taste": "Tab", "umschalter": []}),
            json!({"art": "Einfuegen", "sitzung": "s-1", "text": "zwei\nZeilen"}),
        ]
    );
    // Tab and Escape stay with the program: the focus is still in the terminal (SE2 point 3)
    assert_eq!(l.fokus_kennung().as_deref(), Some("B35"));
}

#[test]
fn shift_insert_asks_for_the_clipboard_outside_macos() {
    let mut l = Lauf::neu(Form::Heute, |_| {});
    l.aktion(l.mit_kennung("B35"), Action::Focus, "Terminal");
    l.bild(vec![Event::Key {
        key: Key::Insert,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    }]);
    let gefragt = l
        .befehle
        .iter()
        .any(|b| matches!(b, egui::ViewportCommand::RequestPaste));
    assert_eq!(gefragt, !cfg!(target_os = "macos"), "{:?}", l.befehle);
    // the answer of the system goes out as Einfuegen, as after Control+V
    let vorher = l.ereignisse().len();
    l.bild(vec![Event::Paste("aus der Ablage".into())]);
    assert!(
        l.ereignisse()[vorher..]
            .iter()
            .any(|e| *e == json!({"art": "Einfuegen", "sitzung": "s-1", "text": "aus der Ablage"}))
    );
}

/// The context menu of a session row stands beside the row, at its top, and covers no row of the sidebar (rust/spec/VERTRAEGE.md, Nachtrag
/// 08.12.2026 point 5): its entries begin right of every row, the first one within the height of the row. The entries carry the
/// bounds (a container of egui has none).
fn menue_neben_der_zeile(l: &Lauf, zeile: &str) {
    let rahmen = |id: NodeId| l.baum.get(&id).and_then(Node::bounds);
    let eintraege: Vec<_> = l
        .baum
        .iter()
        .filter(|(_, n)| n.role() == Role::MenuItem)
        .filter_map(|(id, _)| rahmen(*id))
        .collect();
    assert!(eintraege.len() >= 2, "Einträge des Menüs: {eintraege:?}");
    let menue = eintraege
        .iter()
        .copied()
        .reduce(|a, b| a.union(b))
        .expect("Einträge");
    let z = l
        .mit_kennung(zeile)
        .and_then(rahmen)
        .expect("Zeile mit Rahmen");
    assert!(
        menue.y0 >= z.y0 && menue.y0 < z.y1,
        "oben in der Zeile: Menü {menue:?}, Zeile {z:?}"
    );
    let mut zeilen = 0;
    for (id, n) in &l.baum {
        if n.class_name().is_some_and(|a| a.starts_with("sitzung-s-"))
            && let Some(b) = rahmen(*id)
        {
            zeilen += 1;
            assert!(
                menue.x0 >= b.x1,
                "das Menü {menue:?} verdeckt die Zeile {:?} {b:?}",
                n.class_name()
            );
        }
    }
    assert!(zeilen >= 2, "Zeilen der Leiste: {zeilen}");
}

#[test]
fn the_application_menu_holds_only_entries_of_shown_paths() {
    use fenster::menue::Tat;
    for (form, l) in [("ziel", ziel_abfahren()), ("heute", heute_abfahren())] {
        // no menu button in the title row (as today): under macOS the menu bar of the system, under Windows and Linux
        // the button in the foot of the sidebar next to the gear (G3), below the title row
        let knopf = l.mit_kennung("B75");
        assert_eq!(knopf.is_some(), !cfg!(target_os = "macos"), "{form}");
        if let Some(k) = knopf {
            let oben = l.baum.get(&k).and_then(Node::bounds).map(|b| b.y0);
            let zahnrad = l
                .mit_kennung("B23")
                .and_then(|z| l.baum.get(&z))
                .and_then(Node::bounds);
            assert!(
                oben.is_some_and(|y| y > 400.0),
                "{form}: Menüknopf bei y={oben:?}"
            );
            assert_eq!(oben, zahnrad.map(|b| b.y0), "{form}: neben dem Zahnrad");
        }
        let liste = l.f.anwendungsmenue();
        assert!(!liste.is_empty(), "{form}: Menü leer");
        for m in &liste {
            assert!(!m.eintraege.is_empty(), "{form}: {} ohne Einträge", m.titel);
            for e in &m.eintraege {
                // quitting belongs to the menu itself (B75)
                if e.tat == Tat::Beenden {
                    assert_eq!(e.weg, "B75", "{form}");
                    continue;
                }
                assert!(
                    l.f.zeigt(e.weg),
                    "{form}: {} gehört zu {}, das nicht sichtbar ist",
                    e.text,
                    e.weg
                );
                // every other entry also has its own path in the window
                assert!(
                    e.weg != "B75" && l.gesehen.contains(e.weg),
                    "{form}: {} ({}) hat keinen eigenen Weg im Fenster",
                    e.text,
                    e.weg
                );
            }
        }
        let taten: Vec<Tat> = liste
            .iter()
            .flat_map(|m| m.eintraege.iter().map(|e| e.tat))
            .collect();
        assert!(taten.contains(&Tat::Beenden) && taten.contains(&Tat::Leiste));
        if form == "heute" {
            // the paths of L3 (continue, rename, delete), L1 and L2 (views) stay away today (OF8)
            for t in [
                Tat::Fortsetzen,
                Tat::Umbenennen,
                Tat::Loeschen,
                Tat::Orchestrator,
                Tat::WorkerListe,
            ] {
                assert!(!taten.contains(&t), "heute: {t:?}");
            }
        }
    }
}

#[test]
fn an_entry_of_the_menu_acts_like_its_button() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    let offen = l.f.merken().inspektor_offen;
    let ctx = l.ctx.clone();
    l.f.menue_tat(&ctx, fenster::menue::Tat::Inspektor);
    assert_eq!(l.f.merken().inspektor_offen, !offen);
    l.f.menue_tat(&ctx, fenster::menue::Tat::Einstellungen);
    l.bilder(2);
    assert!(l.mit_kennung("B72").is_some(), "Einstellungen offen");
}

#[test]
fn f6_walks_the_areas_in_a_circle() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    l.klick(l.mit_kennung("B04"), "B04");
    l.aktion(l.mit_kennung("B35"), Action::Focus, "Terminal");
    // terminal -> inspector (open) -> title row -> sidebar -> terminal
    l.taste(Key::F6, Modifiers::NONE);
    let im_inspektor = l
        .fokus
        .and_then(|f| l.baum.get(&f))
        .is_some_and(|n| n.role() == Role::Tab);
    assert!(
        im_inspektor,
        "F6 vom Terminal in den Inspektor, Fokus {:?}",
        l.fokus_kennung()
    );
    l.taste(Key::F6, Modifiers::NONE);
    // the first stop of the title row is the button of the sidebar (B80, OF1 point 2)
    let titel = l.fokus_kennung();
    assert_eq!(titel.as_deref(), Some("B80"), "Titelleiste, erster Halt");
    l.taste(Key::F6, Modifiers::NONE);
    assert_eq!(
        l.fokus_kennung().as_deref(),
        Some("B08"),
        "Leiste, erster Halt"
    );
    l.taste(Key::F6, Modifiers::NONE);
    assert_eq!(
        l.fokus_kennung().as_deref(),
        Some("B35"),
        "zurück im Terminal"
    );
    // Shift+F6 from the terminal: the button of the chosen session (SE2 point 4)
    l.taste(Key::F6, Modifiers::SHIFT);
    assert_eq!(l.fokus_kennung().as_deref(), Some("B10"));
    // F6 never goes to the program
    assert!(
        l.ereignisse()
            .iter()
            .all(|e| e.get("taste").and_then(Value::as_str) != Some("F6"))
    );
}

#[test]
fn every_control_has_a_name() {
    let l = Lauf::neu(Form::Ziel, |_| {});
    let rollen = [
        Role::Button,
        Role::TextInput,
        Role::MultilineTextInput,
        Role::ComboBox,
        Role::Tab,
        Role::ListBoxOption,
    ];
    let ohne: Vec<String> = l
        .baum
        .values()
        .filter(|n| {
            rollen.contains(&n.role())
                && n.label().is_none_or(str::is_empty)
                && n.labelled_by().is_empty()
        })
        .map(|n| format!("{:?} {:?}", n.role(), n.author_id()))
        .collect();
    assert!(ohne.is_empty(), "Bedienelemente ohne Namen: {ohne:?}");
}

#[test]
fn the_window_sessions_stands_by_folder_and_names_the_state_of_the_core() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    l.klick(l.mit_kennung("B08"), "B08");
    assert!(l.mit_kennung("B68").is_some(), "Fenster Sitzungen offen");
    // the headings of the folders and the sessions under them, in the order of the tree
    let liste: Vec<String> = l
        .reihe()
        .iter()
        .filter_map(|id| l.baum.get(id))
        .filter_map(|n| match n.role() {
            Role::Heading if n.class_name() == Some("sitzungen-ordner") => {
                Some(format!("# {}", n.label().unwrap_or_default()))
            }
            Role::ListBoxOption => n.label().map(str::to_owned),
            _ => None,
        })
        .collect();
    assert_eq!(
        liste,
        [
            "# ~/AI/werkbank",
            "Planung Pilot · läuft",
            "Abnahme Fenster · läuft",
            "# ~/AI/kunde-nord",
            "Datenabgleich · beendet · Code 0",
            "Import Altbestand · beendet · Code 137",
        ]
    );
    // one state name: the row of the sidebar says what the window says
    let zeile = l
        .mit_kennung("sitzung-s-4")
        .and_then(|id| l.baum.get(&id))
        .and_then(|n| n.label().map(str::to_owned))
        .unwrap_or_default();
    assert!(zeile.contains("beendet · Code 137"), "{zeile}");
    assert!(
        l.baum
            .values()
            .all(|n| !n.label().unwrap_or_default().contains("abgestürzt")),
        "kein zweiter Zustandsname"
    );
}

// ---- pausing and switching off (E10, E11; contract `seite`, rust/spec/VERTRAEGE.md, addendum 08.12.2026)

/// The name of the row of session `id` in the sidebar; empty without the row.
fn zeilenname(l: &Lauf, id: &str) -> String {
    l.mit_kennung(&format!("sitzung-{id}"))
        .and_then(|k| l.baum.get(&k))
        .and_then(|n| n.label().map(str::to_owned))
        .unwrap_or_default()
}

#[test]
fn pausing_from_the_menu_rests_the_session_and_a_click_wakes_it_in_its_place() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    l.aktion(l.mit_kennung("sitzung-s-2"), Action::Focus, "Zeile s-2");
    l.taste(Key::F10, Modifiers::SHIFT);
    l.klick(l.mit_kennung("B81"), "Pausieren");
    assert!(
        l.ereignisse()
            .contains(&json!({"art": "Pausieren", "sitzung": "s-2"}))
    );
    assert!(
        zeilenname(&l, "s-2").contains("pausiert"),
        "{}",
        zeilenname(&l, "s-2")
    );
    // a paused session has „Abschalten“ and „Fortsetzen“, no „Pausieren“, and „Sitzung schließen“ stays open
    l.aktion(l.mit_kennung("sitzung-s-2"), Action::Focus, "Zeile s-2");
    l.taste(Key::F10, Modifiers::SHIFT);
    assert!(l.mit_kennung("B81").is_none());
    assert!(l.mit_kennung("B82").is_some() && l.mit_kennung("B11").is_some());
    assert!(
        l.mit_kennung("B16").is_none(),
        "kein Löschen einer ruhenden Sitzung"
    );
    l.taste(Key::Escape, Modifiers::NONE);
    // a click wakes it: the event `Wecken`, then the successor takes its place under the same name
    l.klick(l.mit_kennung("sitzung-s-2"), "Zeile s-2");
    assert!(
        l.ereignisse()
            .contains(&json!({"art": "Wecken", "sitzung": "s-2"}))
    );
    assert!(
        zeilenname(&l, "s-2").is_empty(),
        "der Vorgänger ist gefaltet"
    );
    let nachfolger = l
        .baum
        .values()
        .filter_map(|n| n.label())
        .find(|t| t.starts_with("Abnahme Fenster, "))
        .unwrap_or_default()
        .to_owned();
    assert!(nachfolger.contains("läuft"), "{nachfolger}");
}

#[test]
fn a_session_that_cannot_be_continued_shows_pausing_locked_with_its_reason() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    // s-4 is opencode: ended, so no entry; the running copilot session s-1 has both entries open
    l.aktion(l.mit_kennung("sitzung-s-1"), Action::Focus, "Zeile s-1");
    l.taste(Key::F10, Modifiers::SHIFT);
    let b81 = l.mit_kennung("B81").and_then(|k| l.baum.get(&k)).cloned();
    assert!(b81.is_some_and(|n| !n.is_disabled()));
    l.taste(Key::Escape, Modifiers::NONE);
    // a click on a session that is not paused sends no `Wecken`
    l.klick(l.mit_kennung("sitzung-s-3"), "Zeile s-3");
    assert!(
        !l.ereignisse()
            .iter()
            .any(|e| e.get("art").and_then(Value::as_str) == Some("Wecken"))
    );
}

// ---- the choice of model at the start (contract `dienst`, addendum „Modellwahl beim Start“; contract `modellwahl`, section 4)

/// The reason of the choice of the workbench at s-1 and of a fallback without it at s-3, in the words of the browser view
/// (`ansicht::modellwahl`, cases `se10_modellwahl_*` of the contract `seite`).
const GRUND_WERKBANK: &str = "Das gewählte Modell ist nicht wählbar. Modell von der Werkbank gewählt. Die Denkstufe ist die Vorgabe des Programms.";
const GRUND_UNGEPRUEFT: &str =
    "Die Werkbank konnte die Modelle noch nicht prüfen. Die Denkstufe ist aus.";

/// The mock-up of the target state with the field `modellwahl` at s-1 (way (b), the choice of the workbench) and s-3.
fn mit_modellwahl() -> Lauf {
    Lauf::neu(Form::Ziel, |g| {
        let mut g = g.borrow_mut();
        g.modellwahl(
            "s-1",
            json!({"hinweis": "modellwahl.modell_nicht_waehlbar", "weg": "ohne_effort", "wahl": "werkbank"}),
        );
        g.modellwahl(
            "s-3",
            json!({"hinweis": "modellwahl.nicht_geprueft", "weg": "neutraler_effort"}),
        );
    })
}

/// Every text of the tree: name, value and description of each node.
fn alle_texte(l: &Lauf) -> Vec<String> {
    l.baum
        .values()
        .flat_map(|n| [n.label(), n.value(), n.description()])
        .flatten()
        .map(str::to_owned)
        .collect()
}

/// Whether a text carries `auto` as a part of its own: the parts of the rule `modellwahl::fuehrt_auto` and words.
fn mit_auto(t: &str) -> bool {
    t.split(|c: char| ".-_:/@+".contains(c) || c.is_whitespace() || c == ',')
        .any(|w| w.eq_ignore_ascii_case("auto"))
}

/// A node with this class or id: its name and description.
fn name_und_beschreibung(l: &Lauf, kennung: &str) -> (String, Option<String>) {
    let n = l
        .mit_kennung(kennung)
        .and_then(|id| l.baum.get(&id))
        .unwrap_or_else(|| panic!("kein Knoten {kennung}"));
    (
        n.label().unwrap_or_default().to_owned(),
        n.description().map(str::to_owned),
    )
}

#[test]
fn a_row_of_the_sidebar_shows_the_quiet_hint_and_the_reason_in_plain_words() {
    let l = mit_modellwahl();
    // the name says the hint like the page (`aria-label` „…, Modell von der Werkbank gewählt“), the description the reason
    assert_eq!(
        name_und_beschreibung(&l, "sitzung-s-1"),
        (
            "Planung Pilot, s-1, läuft, Modell von der Werkbank gewählt".to_owned(),
            Some(GRUND_WERKBANK.to_owned())
        )
    );
    assert_eq!(
        name_und_beschreibung(&l, "sitzung-s-3"),
        (
            "Datenabgleich, s-3, beendet · Code 0, Von der Werkbank angepasst".to_owned(),
            Some(GRUND_UNGEPRUEFT.to_owned())
        )
    );
    // without the field the row stays as today
    assert_eq!(
        name_und_beschreibung(&l, "sitzung-s-2"),
        ("Abnahme Fenster, s-2, läuft".to_owned(), None)
    );
    // the hint is a third line: the row is one line higher than a row without it
    let hoehe = |k: &str| {
        l.mit_kennung(k)
            .and_then(|id| l.baum.get(&id))
            .and_then(Node::bounds)
            .map_or(0.0, |b| b.y1 - b.y0)
    };
    let (mit, ohne) = (hoehe("sitzung-s-1"), hoehe("sitzung-s-2"));
    assert!(mit > ohne + 10.0, "Zeile mit Hinweis {mit}, ohne {ohne}");
    // a code of the contract is never text
    for t in alle_texte(&l) {
        assert!(
            !t.contains("modellwahl.") && !t.contains("_effort"),
            "Code im Text: {t}"
        );
    }
}

#[test]
fn the_window_sessions_names_the_hint_at_each_option_and_the_reason_of_the_chosen_one() {
    let mut l = mit_modellwahl();
    l.klick(l.mit_kennung("B08"), "B08");
    let optionen: Vec<String> = l
        .reihe()
        .iter()
        .filter_map(|id| l.baum.get(id))
        .filter(|n| n.role() == Role::ListBoxOption)
        .filter_map(|n| n.label().map(str::to_owned))
        .collect();
    assert_eq!(
        optionen,
        [
            "Planung Pilot · läuft · Modell von der Werkbank gewählt",
            "Abnahme Fenster · läuft",
            "Datenabgleich · beendet · Code 0 · Von der Werkbank angepasst",
            "Import Altbestand · beendet · Code 137",
        ]
    );
    assert!(
        l.mit_kennung("sitzung-modellgrund").is_none(),
        "ohne gewählte Sitzung kein Grund"
    );
    // the chosen session with the field: the reason under the list, after the heading of the page
    l.klick(
        l.mit_name(Role::ListBoxOption, "Planung Pilot"),
        "Option s-1",
    );
    assert_eq!(
        name_und_beschreibung(&l, "sitzung-modellgrund").0,
        format!("Start angepasst: {GRUND_WERKBANK}")
    );
    l.klick(
        l.mit_name(Role::ListBoxOption, "Datenabgleich"),
        "Option s-3",
    );
    assert_eq!(
        name_und_beschreibung(&l, "sitzung-modellgrund").0,
        format!("Start angepasst: {GRUND_UNGEPRUEFT}")
    );
    // a session without the field has no reason
    l.klick(
        l.mit_name(Role::ListBoxOption, "Abnahme Fenster"),
        "Option s-2",
    );
    assert!(l.mit_kennung("sitzung-modellgrund").is_none());
    for t in alle_texte(&l) {
        assert!(
            !t.contains("modellwahl.") && !t.contains("_effort"),
            "Code im Text: {t}"
        );
    }
}

/// A route of `Startwahl` version 2 with its fixed model (`None`: the route has none) and the efforts of `copilot`.
fn route(schluessel: &str, art: &str, modell: Option<&str>) -> Value {
    json!({"schluessel": schluessel, "art": art, "klasse": "intern", "modell": modell,
           "efforts": [{"harness": "copilot", "modell": modell.unwrap_or("auto"), "erlaubt": ["low", "medium"],
                        "vorgabe": "medium"}]})
}

/// The starts the window sent, each as its start structure (under `start`) with the identifier beside it. The form of the
/// envelope itself is checked in `the_start_goes_out_in_the_contract_form`.
fn starts(l: &Lauf) -> Vec<Value> {
    l.ereignisse()
        .into_iter()
        .filter(|e| e.get("art").and_then(Value::as_str) == Some("Starten"))
        .map(|e| {
            let mut s = e.get("start").cloned().unwrap_or(Value::Null);
            if let (Some(o), Some(k)) = (s.as_object_mut(), e.get("kennung")) {
                o.insert("kennung".to_owned(), k.clone());
            }
            s
        })
        .collect()
}

/// Clicks the drop-down `kennung` open and then its entry `text`.
fn waehle(l: &mut Lauf, kennung: &str, text: &str) {
    let eintrag = |l: &Lauf| {
        l.knoten(|n| {
            n.author_id() == Some(kennung) && n.role() != Role::ComboBox && n.label() == Some(text)
        })
    };
    // after a choice the first click on the drop-down left its list closed in this runner (measured): at most two clicks
    for _ in 0..2 {
        if eintrag(l).is_none() {
            l.klick(l.mit_kennung(kennung), kennung);
        }
    }
    l.klick(eintrag(l), text);
}

/// The hint of the start form when no model is choosable: the sentence of `modellwahl.keine_waehlbar` in `ansicht::woerter`.
const KEIN_MODELL: &str = "Gerade ist kein Modell wählbar.";

#[test]
fn a_route_without_a_model_never_starts_and_never_offers_auto() {
    for form in [Form::Ziel, Form::Heute] {
        let mut l = Lauf::neu(form, |g| {
            g.borrow_mut().startwahl_routen(json!([
                route("copilot", "cloud", None),
                route("cloud", "cloud", Some("sonnet")),
            ]));
        });
        l.klick(l.mit_kennung("B08"), "B08");
        // "+" empties the form, the first route `copilot` stands chosen; the route without a model: no choice of a model,
        // no `auto` anywhere, the hint instead
        waehle(&mut l, "route-wahl", "copilot");
        assert!(
            l.mit_kennung("modell-wahl").is_none(),
            "{form:?}: keine Wahl ohne wählbares Modell"
        );
        let auto: Vec<String> = alle_texte(&l).into_iter().filter(|t| mit_auto(t)).collect();
        assert!(auto.is_empty(), "{form:?}: auto im Baum: {auto:?}");
        assert_eq!(
            name_und_beschreibung(&l, "modell-hinweis").0,
            KEIN_MODELL,
            "{form:?}"
        );
        let start = l
            .mit_kennung("sitzung-start")
            .and_then(|id| l.baum.get(&id))
            .expect("Starten");
        assert!(start.is_disabled(), "{form:?}: Starten gesperrt");
        assert_eq!(start.description(), Some(KEIN_MODELL), "{form:?}");
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
        assert!(
            starts(&l).is_empty(),
            "{form:?}: kein Start: {:?}",
            starts(&l)
        );
        // a route with its model: the choice shows it, and the start carries it
        waehle(&mut l, "route-wahl", "cloud");
        assert!(l.mit_kennung("modell-hinweis").is_none(), "{form:?}");
        assert!(l.mit_kennung("modell-wahl").is_some(), "{form:?}");
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
        let s = starts(&l);
        assert_eq!(s.len(), 1, "{form:?}: {s:?}");
        assert_eq!(
            (s[0]["route"].as_str(), s[0]["modell"].as_str()),
            (Some("cloud"), Some("sonnet")),
            "{form:?}"
        );
        // back to the route without a model: blocked again, no second start
        waehle(&mut l, "route-wahl", "copilot");
        assert!(l.mit_kennung("modell-hinweis").is_some(), "{form:?}");
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
        assert_eq!(starts(&l).len(), 1, "{form:?}");
    }
}

/// Contract `dienst` (Hülle `{"art": "Starten", "start": …}`; Nachtrag „Start-Kennung“ neben `art`): the window sends the start
/// structure under `start` and the identifier beside it, and no other key on the top level. The service reads the start only
/// there (`starten_form`); a flat start is refused with `start_form`.
#[test]
fn the_start_goes_out_in_the_contract_form() {
    let mut l = Lauf::neu(Form::Ziel, |g| {
        g.borrow_mut()
            .startwahl_routen(json!([route("cloud", "cloud", Some("sonnet"))]));
    });
    l.klick(l.mit_kennung("B08"), "B08");
    waehle(&mut l, "route-wahl", "cloud");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    let gesendet: Vec<Value> = l
        .ereignisse()
        .into_iter()
        .filter(|e| e.get("art").and_then(Value::as_str) == Some("Starten"))
        .collect();
    assert_eq!(gesendet.len(), 1, "{gesendet:?}");
    let e = &gesendet[0];
    let oben: BTreeSet<&str> = e
        .as_object()
        .expect("das Ereignis ist ein Objekt")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(oben, BTreeSet::from(["art", "kennung", "start"]), "{e}");
    assert!(e["start"].is_object(), "{e}");
    assert_eq!(
        (e["start"]["route"].as_str(), e["start"]["modell"].as_str()),
        (Some("cloud"), Some("sonnet")),
        "{e}"
    );
    assert!(
        e["start"].get("art").is_none() && e["start"].get("kennung").is_none(),
        "Art und Kennung stehen nicht in der Struktur: {e}"
    );
    assert!(e["kennung"].as_str().is_some_and(|k| !k.is_empty()), "{e}");
}

#[test]
fn a_fixed_model_with_auto_as_a_part_is_never_sent() {
    // the cases of contract `modellwahl`, section 4, addendum 2: `auto` as a part in any spelling is never choosable,
    // `autopilot` is
    for (modell, startet) in [
        ("auto", false),
        ("AUTO", false),
        ("gpt-5.6-luna-free-auto", false),
        ("a.auto.b", false),
        ("autopilot", true),
        ("gpt-auton", true),
    ] {
        let mut l = Lauf::neu(Form::Ziel, |g| {
            g.borrow_mut()
                .startwahl_routen(json!([route("copilot", "cloud", Some(modell))]));
        });
        l.klick(l.mit_kennung("B08"), "B08");
        assert_eq!(
            l.mit_kennung("modell-hinweis").is_none(),
            startet,
            "{modell}"
        );
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
        let s = starts(&l);
        if startet {
            assert_eq!(s.len(), 1, "{modell}: {s:?}");
            assert_eq!(s[0]["modell"].as_str(), Some(modell));
        } else {
            assert!(s.is_empty(), "{modell}: {s:?}");
            assert!(
                alle_texte(&l).iter().all(|t| !t.contains(modell)),
                "{modell} steht als Wahl"
            );
        }
    }
}

#[test]
fn no_start_of_the_window_ever_carries_auto() {
    // every route of the mock-up and the routes without a model: whatever is chosen, no event carries `auto` as model
    let mut l = Lauf::neu(Form::Ziel, |g| {
        g.borrow_mut().startwahl_routen(json!([
            route("copilot", "cloud", None),
            route("lokal", "lokal", Some("qwen3-coder")),
            route("frei", "cloud", Some("free-auto")),
        ]));
    });
    l.klick(l.mit_kennung("B08"), "B08");
    for r in ["copilot", "lokal", "frei", "copilot"] {
        waehle(&mut l, "route-wahl", r);
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
    }
    let s = starts(&l);
    assert_eq!(s.len(), 1, "nur die Route mit Modell startet: {s:?}");
    for e in &s {
        let m = e["modell"].as_str().unwrap_or_default();
        assert!(!m.is_empty() && !mit_auto(m), "Startmodell {m}");
    }
}

/// What the start `s` carries of the form: route, model, customer, folder and name.
fn formwerte(s: &Value) -> [Value; 5] {
    ["route", "modell", "kunde", "arbeitsordner", "name"].map(|k| s[k].clone())
}

/// "+" empties the start form like the browser view (decision F1, `Startform::leeren`): the route, the customer, the folder and
/// the name of the start before are gone; every choice stands on its first entry again, and the next start carries that.
#[test]
fn plus_empties_the_start_form() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    l.klick(l.mit_kennung("B08"), "B08");
    // the focus stands in the field "Name" (SE2 point 2)
    l.bild(vec![Event::Text("Erster Versuch".into())]);
    l.aktion(
        l.mit_kennung("arbeitsordner-eingabe"),
        Action::Focus,
        "Arbeitsordner",
    );
    l.bild(vec![Event::Text("/heim/beispiel/projekt".into())]);
    waehle(&mut l, "route-wahl", "lokal");
    waehle(&mut l, "kunde-wahl", "kunde-nord");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    let s = starts(&l);
    assert_eq!(s.len(), 1, "{s:?}");
    assert_eq!(
        formwerte(&s[0]),
        [
            json!("lokal"),
            json!("qwen3-coder"),
            json!("kunde-nord"),
            json!("/heim/beispiel/projekt"),
            json!("Erster Versuch")
        ]
    );
    if l.mit_kennung("B68").is_some() {
        l.klick(l.mit_name(Role::Button, "Schließen"), "Schließen");
    }
    assert!(l.mit_kennung("B68").is_none(), "Fenster Sitzungen zu");
    // "+" again: the first route with its model, without a customer, folder and name empty
    l.klick(l.mit_kennung("B08"), "B08");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    let s = starts(&l);
    assert_eq!(s.len(), 2, "{s:?}");
    assert_eq!(
        formwerte(&s[1]),
        [
            json!("cloud"),
            json!("sonnet"),
            Value::Null,
            json!(""),
            json!("")
        ]
    );
}

/// The names the drop-down `Modell` offers, in order, with the chosen one marked: opened when it is closed, then read. In
/// this runner a list opened over AccessKit stays open after a click (measured), so it is read as it stands.
fn modellnamen(l: &mut Lauf) -> Vec<(String, bool)> {
    let eintraege = |l: &Lauf| -> Vec<(String, bool)> {
        l.reihe()
            .into_iter()
            .filter_map(|id| l.baum.get(&id))
            .filter(|n| n.author_id() == Some("modell-wahl") && n.role() != Role::ComboBox)
            .map(|n| {
                (
                    n.label().or(n.value()).unwrap_or_default().to_owned(),
                    n.toggled() == Some(Toggled::True),
                )
            })
            .collect()
    };
    // as in `waehle`: the first click on a drop-down after a choice may leave it closed
    for _ in 0..2 {
        if eintraege(l).is_empty() {
            l.klick(l.mit_kennung("modell-wahl"), "modell-wahl");
        }
    }
    eintraege(l)
}

/// The expected names of [`modellnamen`]: the first one chosen.
fn erste_gewaehlt(namen: &[&str]) -> Vec<(String, bool)> {
    namen
        .iter()
        .enumerate()
        .map(|(i, n)| ((*n).to_owned(), i == 0))
        .collect()
}

/// Contract `dienst`, DI12 point 10 (`routen[].modelle`): a route without a model offers exactly its names for the chosen
/// program. The field `Modell` follows the program like the browser view (`Startform::harness_waehlen`), a name with `auto`
/// as a part is never offered, the start carries the chosen name, and a program without names gives no start but the hint.
#[test]
fn a_route_without_a_model_offers_exactly_its_names_per_program() {
    for form in [Form::Ziel, Form::Heute] {
        let mut r = route("frei", "cloud", None);
        r["modelle"] = json!([
            {"harness": "copilot", "namen": ["gpt-5.6", "claude-sonnet-5.5", "gpt-auto"]},
            {"harness": "pi", "namen": ["qwen3-coder"]},
            {"harness": "opencode", "namen": []},
        ]);
        let mut l = Lauf::neu(form, |g| g.borrow_mut().startwahl_routen(json!([r])));
        l.klick(l.mit_kennung("B08"), "B08");
        // the first program `copilot`: its names without `gpt-auto`, the first one is the default
        assert_eq!(
            modellnamen(&mut l),
            erste_gewaehlt(&["gpt-5.6", "claude-sonnet-5.5"]),
            "{form:?}"
        );
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
        waehle(&mut l, "modell-wahl", "claude-sonnet-5.5");
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
        // the program `pi`: only its name
        waehle(&mut l, "harness-wahl", "pi");
        assert_eq!(
            modellnamen(&mut l),
            erste_gewaehlt(&["qwen3-coder"]),
            "{form:?}"
        );
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
        let s = starts(&l);
        let gesendet: Vec<(&str, &str)> = s
            .iter()
            .map(|e| {
                (
                    e["harness"].as_str().unwrap_or_default(),
                    e["modell"].as_str().unwrap_or_default(),
                )
            })
            .collect();
        assert_eq!(
            gesendet,
            [
                ("copilot", "gpt-5.6"),
                ("copilot", "claude-sonnet-5.5"),
                ("pi", "qwen3-coder")
            ],
            "{form:?}"
        );
        // the program `opencode` has no name: no choice, the hint, "Starten" locked, no start
        waehle(&mut l, "harness-wahl", "opencode");
        assert!(l.mit_kennung("modell-wahl").is_none(), "{form:?}");
        assert_eq!(
            name_und_beschreibung(&l, "modell-hinweis").0,
            KEIN_MODELL,
            "{form:?}"
        );
        l.klick(l.mit_kennung("sitzung-start"), "Starten");
        assert_eq!(starts(&l).len(), 3, "{form:?}: kein Start ohne Namen");
        // back to `copilot`: its names again, and no `auto` anywhere
        waehle(&mut l, "harness-wahl", "copilot");
        assert_eq!(
            modellnamen(&mut l),
            erste_gewaehlt(&["gpt-5.6", "claude-sonnet-5.5"]),
            "{form:?}"
        );
        let auto: Vec<String> = alle_texte(&l).into_iter().filter(|t| mit_auto(t)).collect();
        assert!(auto.is_empty(), "{form:?}: auto im Baum: {auto:?}");
    }
}

/// The error field (B71) of the run: the name of the alert, then heading, text and code. The field is an alert; its
/// heading is hidden from the reader like `fehler-marke` of the browser view, because the alert carries it as its name.
fn fehlerfeld(l: &Lauf) -> [String; 4] {
    let knoten = |k: &str| {
        l.mit_kennung(k)
            .and_then(|id| l.baum.get(&id))
            .unwrap_or_else(|| panic!("kein Knoten {k}"))
    };
    let wert = |k: &str| {
        let n = knoten(k);
        n.value().or(n.label()).unwrap_or_default().to_owned()
    };
    let feld = knoten("B71");
    assert_eq!(feld.role(), Role::Alert, "B71 ist eine Meldung");
    assert!(knoten("fehler-marke").is_hidden(), "Überschrift verborgen");
    [
        feld.label().unwrap_or_default().to_owned(),
        wert("fehler-marke"),
        wert("fehler-text"),
        wert("fehler-code"),
    ]
}

/// Contract `seite`, Nachtrag 29.11.2026 "Nicht gestartet", rule 1: an answer of the service (frame 0x07) carries the
/// heading "Abgelehnt" above its text, as in the browser view; the announcement is `Abgelehnt: <text>`.
#[test]
fn the_error_field_says_rejected_for_an_answer_of_the_service() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    l.klick(l.mit_kennung("B08"), "B08");
    assert!(l.mit_kennung("B71").is_none(), "vorher kein Fehlerfeld");
    // without a folder the mock-up refuses the start as the service does
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    assert_eq!(starts(&l).len(), 1, "der Start ging hinaus");
    assert_eq!(
        fehlerfeld(&l),
        [
            "Abgelehnt",
            "Abgelehnt",
            "Der Arbeitsordner fehlt",
            "start.arbeitsordner_fehlt"
        ]
    );
    assert_eq!(l.f.ansage(), "Abgelehnt: Der Arbeitsordner fehlt");
}

/// Contract `seite`, Nachtrag 29.11.2026 "Keine Antwort", rule 1: after frame 0x08 nobody refused, and no answer says
/// whether a start arrived. The error field carries the heading "Keine Antwort", the sentence about the list of the
/// sessions and the code; the announcement says both. The field stays when the connection ends after the frame.
#[test]
fn the_error_field_says_no_answer_after_frame_0x08() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    l.klick(l.mit_kennung("B08"), "B08");
    assert!(l.mit_kennung("B71").is_none(), "vorher kein Fehlerfeld");
    l.g.borrow_mut().fehler("raster_luecke");
    l.bilder(2);
    let soll = [
        "Keine Antwort",
        "Keine Antwort",
        "Ob der Start ankam, zeigt die Liste der Sitzungen.",
        "raster_luecke",
    ];
    assert_eq!(fehlerfeld(&l), soll);
    assert_eq!(
        l.f.ansage(),
        "Keine Antwort: Ob der Start ankam, zeigt die Liste der Sitzungen."
    );
    l.g.borrow_mut().trennen();
    l.bilder(2);
    assert_eq!(fehlerfeld(&l), soll, "nach dem Ende der Verbindung");
}

/// Contract `seite`, Nachtrag "Die Start-Kennung ist Pflicht", point 4 and "App-Fenster": without randomness of the system no
/// start goes out; the error field shows the refusal of the view itself from the view core (`Kern::kein_zufall`) under
/// "Nicht gestartet", and the announcement says it. With randomness again the next start is an ordinary one.
#[test]
fn without_randomness_no_start_goes_out() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    l.f.zufall = || None;
    l.klick(l.mit_kennung("B08"), "B08");
    ordner_tippen(&mut l, "/heim/beispiel/eins");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    assert_eq!(starts(&l).len(), 0, "kein Start ohne Zufall");
    assert_eq!(
        fehlerfeld(&l),
        [
            ansicht::woerter::NICHT_GESTARTET,
            ansicht::woerter::NICHT_GESTARTET,
            ansicht::woerter::KEIN_ZUFALL,
            ansicht::woerter::KEIN_ZUFALL_CODE
        ]
    );
    assert_eq!(
        l.f.ansage(),
        format!(
            "{}: {}",
            ansicht::woerter::NICHT_GESTARTET,
            ansicht::woerter::KEIN_ZUFALL
        )
    );
    l.f.zufall = || Some([7; 16]);
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    let s = starts(&l);
    assert_eq!(s.len(), 1, "mit Zufall ein Start");
    assert_eq!(s[0]["kennung"], "07070707070707070707070707070707");
}

/// Types `text` into the field "Arbeitsordner" after what stands there.
fn ordner_tippen(l: &mut Lauf, text: &str) {
    l.aktion(
        l.mit_kennung("arbeitsordner-eingabe"),
        Action::Focus,
        "Arbeitsordner",
    );
    l.bild(vec![Event::Text(text.into())]);
    l.bilder(1);
}

/// Contract `dienst`, addendum "Start-Kennung", point 1, and contract `seite` SE6 point 6: every start of the window carries the
/// key `kennung`, 32 lower-case hex characters. It stays while the start has no decided answer, so pressing "Starten" again for
/// the same start repeats it with the same identifier; after `Gestartet` or a rejection, and for a changed start, it is new.
/// Pattern of the seven starts: `a b c c d d e`.
#[test]
fn every_start_carries_its_identifier_and_a_repetition_keeps_it() {
    let mut l = Lauf::neu(Form::Ziel, |_| {});
    l.klick(l.mit_kennung("B08"), "B08");
    // 1 and 2: without a folder the mock-up refuses each start, a decided answer: two presses, two identifiers
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    // 3 and 4: the answer gets lost; the same start again is a repetition with the same identifier
    l.g.borrow_mut().start_ohne_antwort(true);
    ordner_tippen(&mut l, "/heim/beispiel/eins");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    // 5: a changed start gets a new one, 6: its repetition the same, and this time the start arrives (`Gestartet`)
    ordner_tippen(&mut l, "-zwei");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    l.g.borrow_mut().start_ohne_antwort(false);
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    assert!(l.mit_kennung("B68").is_none(), "gestartet: Fenster zu");
    // 7: the same start once more after `Gestartet` is a new start with a new identifier
    l.klick(l.mit_kennung("B08"), "B08");
    ordner_tippen(&mut l, "/heim/beispiel/eins-zwei");
    l.klick(l.mit_kennung("sitzung-start"), "Starten");
    let s = starts(&l);
    let ordner: Vec<&str> = s
        .iter()
        .map(|e| e["arbeitsordner"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        ordner,
        [
            "",
            "",
            "/heim/beispiel/eins",
            "/heim/beispiel/eins",
            "/heim/beispiel/eins-zwei",
            "/heim/beispiel/eins-zwei",
            "/heim/beispiel/eins-zwei"
        ]
    );
    let kennungen: Vec<&str> = s
        .iter()
        .map(|e| {
            e["kennung"]
                .as_str()
                .unwrap_or_else(|| panic!("Start ohne kennung: {e}"))
        })
        .collect();
    for k in &kennungen {
        assert!(
            k.len() == 32 && k.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')),
            "Form der Kennung: {k}"
        );
    }
    // the pattern: equal marks are equal identifiers, different marks different ones
    let muster = ['a', 'b', 'c', 'c', 'd', 'd', 'e'];
    for i in 0..muster.len() {
        for j in 0..i {
            assert_eq!(
                kennungen[i] == kennungen[j],
                muster[i] == muster[j],
                "Start {} ({}) gegen Start {} ({}): {kennungen:?}",
                i + 1,
                muster[i],
                j + 1,
                muster[j]
            );
        }
    }
}

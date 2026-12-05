//! A191 (check H4): every operating element of the window has a role and a name. Measured on the accessibility tree of
//! egui as the platform adapters of AccessKit pass it on: AT-SPI under Linux (Orca), UI Automation under Windows. The
//! adapters drop nodes of the roles `GenericContainer` and `TextRun` (their children move up) and hidden subtrees
//! (`accesskit_consumer`, `filters.rs`, `common_filter`); a node of role `Label` takes its name from its value, every
//! other node from its label or from the nodes it is labelled by (`accesskit_atspi_common`, `NodeWrapper::name`).
//!
//! Every situation of [`fenster::szenen`] and the start without a situation is measured, as the viewer of the situation.

use std::collections::{BTreeMap, BTreeSet};

use egui::accesskit::{Action, Node, NodeId, Role};
use egui::{Pos2, RawInput, Rect, vec2};
use fenster::attrappe::Form;
use fenster::fenster::Szene;

/// The roles of an operating element; a node with the action `Click` or `Focus` is one as well.
const BEDIENROLLEN: &[Role] = &[
    Role::Button,
    Role::DefaultButton,
    Role::CheckBox,
    Role::Switch,
    Role::RadioButton,
    Role::ComboBox,
    Role::EditableComboBox,
    Role::TextInput,
    Role::MultilineTextInput,
    Role::SearchInput,
    Role::Tab,
    Role::MenuItem,
    Role::MenuItemCheckBox,
    Role::MenuItemRadio,
    Role::ListBoxOption,
    Role::Slider,
    Role::SpinButton,
    Role::Link,
    Role::TreeItem,
    Role::DisclosureTriangle,
    Role::ColorWell,
];

/// The tree of the last frame of the window on the target state of the mock-up, with `szene` set after the first frames.
fn baum(szene: Option<&Szene>, admin: bool) -> (BTreeMap<NodeId, Node>, NodeId) {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    fenster::einrichten(&ctx);
    let (mut f, g) = fenster::mit_attrappe(Form::Ziel);
    g.borrow_mut().admin_setzen(admin);
    f.system_dunkel = Some(true);
    let mut knoten = BTreeMap::new();
    let mut wurzel = None;
    for i in 0..20_u8 {
        if i == 3
            && let Some(s) = szene
        {
            f.szene(s);
        }
        let eingabe = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
            time: Some(f64::from(i) * 0.05),
            focused: true,
            ..RawInput::default()
        };
        let mut aus = ctx.run_ui(eingabe, |ui| f.zeichnen(ui));
        aus.textures_delta.clear();
        if let Some(u) = aus.platform_output.accesskit_update.take() {
            if let Some(t) = u.tree {
                wurzel = Some(t.root);
            }
            knoten = u.nodes.into_iter().collect();
        }
    }
    (knoten, wurzel.expect("a tree with a root"))
}

/// The name a screen reader reads for `n`, as the adapters build it.
fn name(baum: &BTreeMap<NodeId, Node>, n: &Node) -> String {
    let eigener = |k: &Node| {
        if k.role() == Role::Label {
            k.value().map(str::to_owned)
        } else {
            k.label().map(str::to_owned)
        }
    };
    if n.role() == Role::Label {
        return n.value().unwrap_or_default().to_owned();
    }
    if let Some(l) = n.label() {
        return l.to_owned();
    }
    n.labelled_by()
        .iter()
        .filter_map(|id| baum.get(id).and_then(eigener))
        .collect::<Vec<_>>()
        .join(" ")
}

/// One node as the adapters pass it on.
struct Sichtbar<'a> {
    knoten: &'a Node,
    name: String,
    pfad: String,
}

/// The nodes the adapters pass on, in the order of the tree, with the path of roles above each.
fn sichtbare(baum: &BTreeMap<NodeId, Node>, wurzel: NodeId) -> Vec<Sichtbar<'_>> {
    let mut aus = Vec::new();
    let mut stapel = vec![(wurzel, String::new())];
    let mut gesehen = BTreeSet::new();
    while let Some((id, pfad)) = stapel.pop() {
        if !gesehen.insert(id) {
            continue;
        }
        let Some(n) = baum.get(&id) else { continue };
        if n.is_hidden() {
            continue;
        }
        let weiter = if matches!(n.role(), Role::GenericContainer | Role::TextRun) {
            pfad.clone()
        } else {
            aus.push(Sichtbar {
                knoten: n,
                name: name(baum, n),
                pfad: pfad.clone(),
            });
            format!("{pfad}/{:?}", n.role())
        };
        stapel.extend(n.children().iter().rev().map(|k| (*k, weiter.clone())));
    }
    aus
}

fn bedienelement(n: &Node) -> bool {
    BEDIENROLLEN.contains(&n.role())
        || n.supports_action(Action::Click)
        || n.supports_action(Action::Focus)
}

/// Every situation, its name and the viewer: the start without a situation and those of [`fenster::szenen`].
fn lagen() -> Vec<(String, Option<Szene>, bool)> {
    let mut v = vec![("start".to_owned(), None, false)];
    v.extend(
        fenster::szenen()
            .into_iter()
            .map(|(n, s, a)| (n.to_owned(), Some(s), a)),
    );
    v
}

/// The roles that always need a name besides the operating elements: what a screen reader announces when the focus enters
/// it (window, dialogs, lists, landmarks) and a text (`Label`), whose name is the text.
const NAMENSPFLICHT: &[Role] = &[
    Role::Window,
    Role::Dialog,
    Role::AlertDialog,
    Role::ScrollBar,
    Role::Label,
    Role::TabList,
    Role::TabPanel,
    Role::List,
    Role::ListBox,
    Role::Table,
    Role::Navigation,
    Role::Banner,
    Role::Complementary,
    Role::MenuBar,
];

/// What the adapters would pass on without a role or a name, in one situation.
fn befunde(lage: &str, b: &BTreeMap<NodeId, Node>, w: NodeId, bedien: &mut usize) -> Vec<String> {
    let mut fehler = Vec::new();
    for s in sichtbare(b, w) {
        let n = s.knoten;
        let wo = format!(
            "{lage}: {:?} unter {} ({:?})",
            n.role(),
            s.pfad,
            n.author_id()
        );
        if bedienelement(n) {
            *bedien += 1;
        }
        if n.role() == Role::Unknown {
            fehler.push(format!("{wo} ohne Rolle"));
        }
        // under Linux a role description makes the AT-SPI role `extended`, which the adapter cannot name
        if cfg!(target_os = "linux") && n.role_description().is_some() {
            fehler.push(format!(
                "{wo} mit Rollenbeschreibung: AT-SPI-Rolle extended"
            ));
        }
        // a blank line of a terminal is a text without characters: the row stays, as in the grid
        let leere_zeile = n.role() == Role::Label && s.pfad.contains("MultilineTextInput");
        if (bedienelement(n) || (NAMENSPFLICHT.contains(&n.role()) && !leere_zeile))
            && s.name.trim().is_empty()
        {
            fehler.push(format!("{wo} ohne Name"));
        }
    }
    fehler
}

#[test]
fn every_operating_element_has_a_role_and_a_name() {
    let mut fehler = Vec::new();
    let mut bedien = 0;
    for (lage, szene, admin) in lagen() {
        let (b, w) = baum(szene.as_ref(), admin);
        fehler.extend(befunde(&lage, &b, w, &mut bedien));
    }
    assert!(bedien > 500, "zu wenige Bedienelemente: {bedien}");
    assert!(
        fehler.is_empty(),
        "{} Elemente ohne Rolle oder Namen:\n{}",
        fehler.len(),
        fehler.join("\n")
    );
}

#[test]
fn the_terminal_is_described_where_its_adapter_can_name_the_role() {
    // the terminal and the six tiles: under Windows and macOS the type of control is „Terminal“, under Linux the role
    // stays „entry“ without a description (A191, AT-SPI 04.12.2026)
    for (lage, szene) in [
        ("start", None),
        ("worker-kacheln", Some(Szene::WorkerKacheln)),
    ] {
        let (b, w) = baum(szene.as_ref(), false);
        let terminals: Vec<&Node> = sichtbare(&b, w)
            .into_iter()
            .map(|s| s.knoten)
            .filter(|n| n.role() == Role::MultilineTextInput)
            .collect();
        assert!(!terminals.is_empty(), "{lage}");
        for n in terminals {
            let soll = if cfg!(target_os = "linux") {
                None
            } else {
                Some("Terminal")
            };
            assert_eq!(n.role_description(), soll, "{lage}: {:?}", n.label());
            assert!(
                n.label().is_some_and(|l| l.starts_with("Terminal ")),
                "{lage}"
            );
        }
    }
}

#[test]
fn the_window_is_named_by_its_title() {
    let (b, w) = baum(None, false);
    assert_eq!(b[&w].label(), Some(fenster::fenster::FENSTERTITEL));
}

#[test]
fn the_measure_finds_what_the_adapters_would_pass_on_without_a_name() {
    // the counter itself: a button without label below a generic container, a hidden button, a label with only `label`,
    // a label with its value and a dialog without a name are seen as the adapters see them
    let mut b = BTreeMap::new();
    let mut wurzel = Node::new(Role::Window);
    wurzel.set_label("Werkbank");
    wurzel.set_children(vec![NodeId(1), NodeId(2), NodeId(4), NodeId(5), NodeId(6)]);
    b.insert(NodeId(0), wurzel);
    let mut huelle = Node::new(Role::GenericContainer);
    huelle.set_children(vec![NodeId(3)]);
    b.insert(NodeId(1), huelle);
    let mut ohne = Node::new(Role::Button);
    ohne.add_action(Action::Click);
    b.insert(NodeId(3), ohne);
    let mut verborgen = Node::new(Role::Button);
    verborgen.set_hidden();
    b.insert(NodeId(2), verborgen);
    let mut text = Node::new(Role::Label);
    text.set_value("Sitzungen");
    b.insert(NodeId(4), text);
    let mut nur_label = Node::new(Role::Label);
    nur_label.set_label("Tasten gehen an das Programm.");
    b.insert(NodeId(5), nur_label);
    b.insert(NodeId(6), Node::new(Role::Dialog));
    let s = sichtbare(&b, NodeId(0));
    let rollen: Vec<Role> = s.iter().map(|k| k.knoten.role()).collect();
    assert_eq!(
        rollen,
        [
            Role::Window,
            Role::Button,
            Role::Label,
            Role::Label,
            Role::Dialog
        ]
    );
    assert!(bedienelement(s[1].knoten) && s[1].name.is_empty());
    assert_eq!(s[2].name, "Sitzungen");
    assert_eq!(s[3].name, "");
    let mut bedien = 0;
    let f = befunde("probe", &b, NodeId(0), &mut bedien);
    assert_eq!(bedien, 1);
    assert_eq!(f.len(), 3, "{f:#?}");
    assert!(
        f[0].contains("Button") && f[1].contains("Label") && f[2].contains("Dialog"),
        "{f:#?}"
    );
}

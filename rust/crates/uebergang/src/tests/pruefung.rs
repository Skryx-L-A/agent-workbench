use std::collections::BTreeMap;

use super::{HASH_A, HASH_B, einheit, kd, klassen};
use crate::eingabe::{IstEintrag, IstStand};
use crate::pruefung::{Pruefung, pruefen};
use crate::rechnung::{Einheit, Herkunft, Kopf, Rechnung, Roh, rechnen};

const HASH_C: &str = "3f83149737e476e454921c98173615e92d663b943ba93c4d10158927dde67634";

fn einheiten() -> Vec<Einheit> {
    vec![
        einheit("f1/a.md", HASH_A, Kopf::Fehlt),
        einheit("f1/b.md", HASH_B, Kopf::Fehlt),
        einheit("f2/c.md", HASH_C, Kopf::Fehlt),
    ]
}

fn alt() -> BTreeMap<String, String> {
    einheiten().into_iter().map(|e| (e.rel, e.sha256)).collect()
}

fn lauf() -> Rechnung {
    rechnen(&klassen(), &kd(), None, &einheiten())
}

fn pruefe(jetzt: &[Einheit], r: &Rechnung, ist: Option<&IstStand>) -> Pruefung {
    pruefen(
        &klassen(),
        &alt(),
        jetzt,
        &r.regeldatei,
        &r.klassenstand,
        ist,
    )
}

#[test]
fn the_state_right_after_the_run_is_green() {
    let p = pruefe(&einheiten(), &lauf(), None);
    assert!(p.gruen(), "{p:?}");
    assert!(p.stand_passt);
    assert_eq!(
        p,
        Pruefung {
            stand_passt: true,
            ..Pruefung::default()
        }
    );
}

#[test]
fn a_deleted_note_and_a_changed_stamp_show_both_paths() {
    let mut r = lauf();
    r.klassenstand.einheiten[0].geerbt = "oeffentlich".to_owned();
    let jetzt = &einheiten()[..2];
    let p = pruefe(jetzt, &r, None);
    assert_eq!(p.fehlend, ["f2/c.md"]);
    assert_eq!(p.klasse_abweichend, ["f1/a.md"]);
    assert!(p.zusaetzlich.is_empty() && p.geaendert.is_empty() && p.unter_ist.is_empty());
    assert!(p.stand_passt);
    assert!(!p.gruen());
}

#[test]
fn a_note_missing_from_the_stamps_is_missing_and_a_new_one_is_extra() {
    let mut r = lauf();
    r.klassenstand.einheiten.remove(2);
    let mut jetzt = einheiten();
    jetzt.push(einheit("f1/neu.md", HASH_A, Kopf::Fehlt));
    let p = pruefe(&jetzt, &r, None);
    assert_eq!(p.fehlend, ["f2/c.md"]);
    assert_eq!(p.zusaetzlich, ["f1/neu.md"]);
}

#[test]
fn a_note_that_changed_is_listed_once_as_changed() {
    let r = lauf();
    let mut jetzt = einheiten();
    jetzt[1].sha256 = HASH_C.to_owned();
    let p = pruefe(&jetzt, &r, None);
    assert_eq!(p.geaendert, ["f1/b.md"]);
    assert!(!p.gruen());
}

#[test]
fn a_changed_head_changes_the_stamp() {
    let r = lauf();
    let mut jetzt = einheiten();
    jetzt[1].kopf = Kopf::Felder {
        datenklasse: Some(Roh::Text("vertraulich".to_owned())),
        kunde: None,
    };
    let p = pruefe(&jetzt, &r, None);
    assert_eq!(p.klasse_abweichend, ["f1/b.md"]);
}

#[test]
fn a_stamp_made_for_another_note_state_deviates() {
    let mut r = lauf();
    r.klassenstand.einheiten[1].sha256 = HASH_C.to_owned();
    let p = pruefe(&einheiten(), &r, None);
    assert_eq!(p.klasse_abweichend, ["f1/b.md"]);
}

#[test]
fn a_changed_rule_file_does_not_fit_the_stamps() {
    let mut r = lauf();
    r.regeldatei.vorgabe = "vertraulich".to_owned();
    let p = pruefe(&einheiten(), &r, None);
    assert!(!p.stand_passt);
    assert!(!p.gruen());
}

#[test]
fn each_part_of_the_stamp_counts() {
    for teil in 0..4 {
        let mut r = lauf();
        let stempel = &mut r.klassenstand.einheiten[0];
        match teil {
            0 => stempel.geerbt = "vertraulich".to_owned(),
            1 => stempel.klasse = Some("kundendaten".to_owned()),
            2 => stempel.kunden = vec!["k-brot".to_owned()],
            _ => stempel.herkunft = Herkunft::IstStand,
        }
        let p = pruefe(&einheiten(), &r, None);
        assert_eq!(p.klasse_abweichend, ["f1/a.md"], "part {teil}");
    }
}

fn ist_stand(ordner: &[(&str, &str)]) -> IstStand {
    IstStand {
        sha256: String::new(),
        ordner: ordner
            .iter()
            .map(|(o, k)| {
                (
                    (*o).to_owned(),
                    IstEintrag {
                        klasse: (*k).to_owned(),
                        kunden: Vec::new(),
                    },
                )
            })
            .collect(),
        vorgabe: IstEintrag {
            klasse: "intern".to_owned(),
            kunden: Vec::new(),
        },
    }
}

#[test]
fn a_folder_below_the_old_state_without_the_right_to_lower_is_listed() {
    let r = lauf();
    let p = pruefe(&einheiten(), &r, Some(&ist_stand(&[("f1", "vertraulich")])));
    assert_eq!(p.unter_ist, ["f1"]);
    assert!(!p.gruen());
    let gleich = pruefe(&einheiten(), &r, Some(&ist_stand(&[("f1", "intern")])));
    assert_eq!(gleich.unter_ist, [] as [String; 0]);
    assert!(gleich.gruen());
    let ohne = pruefe(&einheiten(), &r, None);
    assert_eq!(ohne.unter_ist, [] as [String; 0]);
}

#[test]
fn an_entry_that_may_lower_is_not_listed() {
    let mut r = lauf();
    if let Some(regel) = r.regeldatei.ordner.get_mut("f1") {
        regel.senken = true;
    }
    let p = pruefe(&einheiten(), &r, Some(&ist_stand(&[("f1", "vertraulich")])));
    assert_eq!(p.unter_ist, [] as [String; 0]);
}

#[test]
fn a_folder_without_entry_is_compared_with_the_default_of_the_old_state() {
    let r = rechnen(
        &klassen(),
        &kd(),
        None,
        &[einheit("f3/x.md", HASH_A, Kopf::Fehlt)],
    );
    let mut alt = BTreeMap::new();
    alt.insert("f3/x.md".to_owned(), HASH_A.to_owned());
    let mut ist = ist_stand(&[]);
    ist.vorgabe.klasse = "kundendaten".to_owned();
    let p = pruefen(
        &klassen(),
        &alt,
        &[einheit("f3/x.md", HASH_A, Kopf::Fehlt)],
        &r.regeldatei,
        &r.klassenstand,
        Some(&ist),
    );
    assert_eq!(p.unter_ist, ["f3"]);
}

#[test]
fn a_customer_of_the_old_state_that_the_rule_lacks_is_listed() {
    let r = lauf();
    let mut ist = ist_stand(&[]);
    ist.ordner.insert(
        "f2".to_owned(),
        IstEintrag {
            klasse: "kundendaten".to_owned(),
            kunden: vec!["k-brot".to_owned()],
        },
    );
    let p = pruefe(&einheiten(), &r, Some(&ist));
    assert_eq!(p.unter_ist, ["f2"]);
    assert!(!p.gruen());

    ist.ordner.insert(
        "f2".to_owned(),
        IstEintrag {
            klasse: "kundendaten".to_owned(),
            kunden: vec!["k-rad".to_owned()],
        },
    );
    let p = pruefe(&einheiten(), &r, Some(&ist));
    assert_eq!(p.unter_ist, [] as [String; 0]);
    assert!(p.gruen());
}

#[test]
fn an_entry_with_senken_hides_a_lost_customer() {
    let mut r = lauf();
    let mut ist = ist_stand(&[]);
    ist.ordner.insert(
        "f2".to_owned(),
        IstEintrag {
            klasse: "kundendaten".to_owned(),
            kunden: vec!["k-brot".to_owned()],
        },
    );
    if let Some(regel) = r.regeldatei.ordner.get_mut("f2") {
        regel.senken = true;
    }
    let p = pruefe(&einheiten(), &r, Some(&ist));
    assert_eq!(p.unter_ist, [] as [String; 0]);
}

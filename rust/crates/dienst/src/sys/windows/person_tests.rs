//! The fixed call `wb-dienst.exe --startdatei-der-person` (decision of the orchestrator, 16.12.2026): the path of the start file of
//! the person and the exact owner and list of `kern.json`.

use std::path::Path;

use super::{
    PERSON_FA, PERSON_FR, person_code, person_liste_genau, person_pfad, startdatei_der_person,
};

/// The person of the cases.
fn person() -> winsys::Sid {
    winsys::Sid::aus_text("S-1-5-21-1-2-3-1001").expect("SID")
}

fn erlaubt(maske: u32, sid: winsys::Sid) -> winsys::Ace {
    winsys::Ace {
        erlaubt: true,
        verboten: false,
        flags: 0,
        maske,
        sid,
    }
}

/// `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<person>)`.
fn genau() -> winsys::Deskriptor {
    winsys::Deskriptor {
        besitzer: winsys::Sid::administratoren(),
        geschuetzt: true,
        eintraege: vec![
            erlaubt(PERSON_FA, winsys::Sid::administratoren()),
            erlaubt(PERSON_FA, winsys::Sid::system()),
            erlaubt(PERSON_FR, person()),
        ],
    }
}

#[test]
fn der_pfad_liegt_im_laufordner_der_person() {
    assert_eq!(
        person_pfad(Path::new(r"C:\ProgramData"), "S-1-5-21-1-2-3-1001"),
        Path::new(r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-1-2-3-1001\kern.json")
    );
    // the SID in the form of `ConvertSidToStringSidW`, capital `S`
    assert_eq!(person().text(), "S-1-5-21-1-2-3-1001");
}

#[test]
fn nur_die_genaue_liste_gilt() {
    assert!(person_liste_genau(&genau(), &person()));
    let fremd = winsys::Sid::aus_text("S-1-5-21-1-2-3-1002").expect("SID");
    let mut abweichungen: Vec<winsys::Deskriptor> = Vec::new();
    // owner SYSTEM or the person
    for besitzer in [winsys::Sid::system(), person()] {
        let mut d = genau();
        d.besitzer = besitzer;
        abweichungen.push(d);
    }
    // not protected
    let mut d = genau();
    d.geschuetzt = false;
    abweichungen.push(d);
    // the person may write, another person reads, an inherited entry, another order, one entry more, one less, a deny entry
    let mut d = genau();
    d.eintraege[2].maske = PERSON_FA;
    abweichungen.push(d);
    let mut d = genau();
    d.eintraege[2].sid = fremd.clone();
    abweichungen.push(d);
    let mut d = genau();
    d.eintraege[1].flags = 0x10;
    abweichungen.push(d);
    let mut d = genau();
    d.eintraege.swap(0, 1);
    abweichungen.push(d);
    let mut d = genau();
    d.eintraege.push(erlaubt(PERSON_FR, fremd.clone()));
    abweichungen.push(d);
    let mut d = genau();
    d.eintraege.pop();
    abweichungen.push(d);
    let mut d = genau();
    d.eintraege.push(winsys::Ace {
        erlaubt: false,
        verboten: true,
        flags: 0,
        maske: PERSON_FA,
        sid: fremd,
    });
    abweichungen.push(d);
    for (i, d) in abweichungen.iter().enumerate() {
        assert!(!person_liste_genau(d, &person()), "{i}");
    }
    // the list of another person is not the list of this one
    assert!(!person_liste_genau(
        &genau(),
        &winsys::Sid::aus_text("S-1-5-21-1-2-3-1002").expect("SID")
    ));
}

#[test]
fn jede_abweichung_hat_einen_festen_code() {
    for (f, code) in [
        (winsys::Fehler::Fehlt, "person.fehlt"),
        (winsys::Fehler::Umgelenkt, "person.umgelenkt"),
        (winsys::Fehler::Art, "person.art"),
        (winsys::Fehler::Volume, "person.volume"),
        (winsys::Fehler::Fremd, "person.besitzer"),
        (winsys::Fehler::Offen, "person.liste"),
        (winsys::Fehler::Form, "person.form"),
        (winsys::Fehler::Os(5), "person.nicht_lesbar"),
    ] {
        assert_eq!(person_code(f), code, "{f:?}");
    }
}

#[test]
fn die_startdatei_der_person_auf_diesem_rechner() {
    // the folder of the package may be there or not; either the checked path in its form or exit code 2 with a fixed code
    match startdatei_der_person() {
        Ok(pfad) => {
            let sid = winsys::eigene_sid().expect("own SID");
            let daten = winsys::programmdaten().expect("ProgramData");
            assert_eq!(pfad, person_pfad(&daten, &sid.text()));
        }
        Err(f) => {
            assert_eq!(f.code, 2);
            assert!(
                f.text
                    .starts_with("Startdatei der Person ungueltig: person."),
                "{}",
                f.text
            );
        }
    }
}

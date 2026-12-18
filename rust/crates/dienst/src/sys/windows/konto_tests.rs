//! DI-L11 point 4 under Windows (decision of the orchestrator, 16.12.2026): the admins of the Firmenvorgabe and the own account.
//! A name goes to `LookupAccountNameW`; only a `SidTypeUser` with a SID of the form of `peerkanal::Sid` gives the identifier
//! `sid-<SID in lower case>`. An unknown name gives no admin (fail closed).

use super::{SID_TYPE_USER, eigenes_konto, kennung_aus_nachschlag, konto_kennung, konto_name};

/// `SidTypeGroup`, `SidTypeAlias` and `SidTypeWellKnownGroup` of `SID_NAME_USE`.
const ANDERE_ARTEN: [i32; 3] = [2, 4, 5];

#[test]
fn eine_sid_der_art_user_gibt_die_kleine_kennung() {
    assert_eq!(
        kennung_aus_nachschlag("S-1-5-21-1-2-3-1001", SID_TYPE_USER),
        Some("sid-s-1-5-21-1-2-3-1001".to_owned())
    );
}

#[test]
fn ein_konto_von_entra_id_wird_als_admin_aufgeloest() {
    // an Entra ID account: `S-1-12-1-` and four numbers, of the kind `SidTypeUser`
    assert_eq!(
        kennung_aus_nachschlag(
            "S-1-12-1-1111111111-2222222222-3333333333-4444444444",
            SID_TYPE_USER
        ),
        Some("sid-s-1-12-1-1111111111-2222222222-3333333333-4444444444".to_owned())
    );
}

#[test]
fn nur_ein_konto_der_art_user_ist_eine_person() {
    for art in ANDERE_ARTEN {
        assert_eq!(
            kennung_aus_nachschlag("S-1-5-21-1-2-3-1001", art),
            None,
            "{art}"
        );
    }
    // a group of the machine and a SID of another form, even of the kind user
    for sid in [
        "S-1-5-32-544",
        "S-1-1-0",
        "S-1-5-21-1-2-3",
        "s-1-5-21-1-2-3-1001",
    ] {
        assert_eq!(kennung_aus_nachschlag(sid, SID_TYPE_USER), None, "{sid}");
    }
}

#[test]
fn ein_unbekannter_name_gibt_keinen_admin() {
    assert_eq!(konto_kennung("kein-konto-dieses-namens-xq7"), None);
    // a group of the machine is no person
    assert_eq!(konto_kennung("administrators"), None);
    // other forms never reach the system
    for falsch in ["Kein Konto", "", "a\\b", "S-1-5-18", "x\u{0}y"] {
        assert_eq!(konto_kennung(falsch), None, "{falsch:?}");
    }
    assert_eq!(
        crate::firmenvorgabe::kennung_von("kein-konto-dieses-namens-xq7"),
        None
    );
}

#[test]
fn das_eigene_konto_kommt_aus_dem_eigenen_token() {
    let sid = peerkanal::eigene_sid().expect("own SID");
    let name = eigenes_konto().expect("own account");
    assert_eq!(Some(name.clone()), konto_name(sid.als_str()));
    assert_eq!(crate::arbeitskopie::eigenes_konto(), Some(name.clone()));
    // the name of the own account goes back to the same SID, in the small form
    let kennung = crate::stelle::sid_kennung(sid.als_str());
    assert_eq!(konto_kennung(&name), Some(kennung.clone()));
    assert_eq!(crate::firmenvorgabe::kennung_von(&name), Some(kennung));
}

#[test]
fn der_kurze_name_des_eigenen_kontos_gibt_dieselbe_kennung() {
    // the form of a name in the Firmenvorgabe: the part after the domain, in lower case; with an Entra ID account this measures
    // whether `LookupAccountNameW` finds the account by its short name
    let sid = peerkanal::eigene_sid().expect("own SID");
    let name = eigenes_konto().expect("own account");
    let kurz = name.rsplit('\\').next().expect("name").to_ascii_lowercase();
    assert!(regelebenen::vorgabe::ist_konto(&kurz), "{kurz}");
    assert_eq!(
        konto_kennung(&kurz),
        Some(crate::stelle::sid_kennung(sid.als_str()))
    );
}

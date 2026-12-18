//! DI-L11 points 2 to 4 under Windows: the account of the client of the local way, the one permission of the server and the access
//! list of a real pipe of the service, read back at the handle.

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use peerkanal::{Erlaubnis, Peer, System};

use super::{
    ACCESS_ALLOWED_ACE_TYPE, READ_CONTROL, eigene_sid, konto_name, lokal_erlaubnis, lokal_konto,
    sicherheit_lesen,
};
use crate::lokal::{Lokal, Wer};

/// The access mask of the one entry of the pipe (DI-L11 point 3): `FILE_GENERIC_READ | FILE_GENERIC_WRITE` without
/// `FILE_CREATE_PIPE_INSTANCE`.
const PIPE_MASKE: u32 = 0x0012_019F;

/// A measurement of Windows with the SID `sid`.
fn peer_mit(system: System, sid: Option<&str>) -> Peer {
    let mut p = Peer::leer(system);
    p.sid = sid.map(str::to_owned);
    p
}

#[test]
fn das_eigene_konto_hat_den_namen_von_lookupaccountsidw() {
    let sid = peerkanal::eigene_sid().expect("own SID");
    let name = konto_name(sid.als_str()).expect("name of the own SID");
    assert_ne!(name, "");
    assert_eq!(
        lokal_konto(&peer_mit(System::Windows, Some(sid.als_str()))),
        Some(Wer::windows(sid.als_str().to_owned(), name))
    );
}

#[test]
fn ein_fremdes_system_gibt_kein_konto() {
    let sid = peerkanal::eigene_sid().expect("own SID");
    for system in [System::Linux, System::Macos] {
        let mut p = peer_mit(system, Some(sid.als_str()));
        p.uid = Some(1000);
        assert_eq!(lokal_konto(&p), None, "{system:?}");
    }
}

#[test]
fn eine_unbekannte_sid_gibt_kein_konto() {
    // a SID of the form of an account that no system knows, and a measurement without a SID
    let unbekannt = "S-1-5-21-1111111111-2222222222-3333333333-999999";
    assert_eq!(konto_name(unbekannt), None);
    assert_eq!(
        lokal_konto(&peer_mit(System::Windows, Some(unbekannt))),
        None
    );
    assert_eq!(lokal_konto(&peer_mit(System::Windows, None)), None);
    assert_eq!(
        lokal_konto(&peer_mit(System::Windows, Some("kein-sid"))),
        None
    );
}

#[test]
fn die_eine_erlaubnis_ist_die_eigene_sid() {
    let sid = peerkanal::eigene_sid().expect("own SID");
    assert_eq!(
        lokal_erlaubnis().expect("permission"),
        Erlaubnis::Windows {
            sid,
            appcontainer_sid: None,
        }
    );
}

#[test]
fn die_liste_einer_echten_pipe_hat_genau_einen_eintrag() {
    // the name of a pipe holds for the whole machine: one of its own for this test
    let kanal = format!("wb-dienst-acl-{}", std::process::id());
    let lokal = Lokal::anlegen(&kanal, Path::new("unbenutzt")).expect("server of the local way");
    // a client handle with READ_CONTROL only, read back at the handle with `GetSecurityInfo` (DACL_SECURITY_INFORMATION)
    let griff = OpenOptions::new()
        .access_mode(READ_CONTROL)
        .open(format!(r"\\.\pipe\{kanal}"))
        .expect("open the pipe");
    let s = sicherheit_lesen(&griff).expect("access list");
    let eigen = eigene_sid().expect("own SID");
    assert!(s.geschuetzt, "the list is protected");
    assert_eq!(s.besitzer.as_deref(), Some(eigen.as_slice()), "owner");
    let liste = s.eintraege.expect("a list, not a null DACL");
    assert_eq!(liste.len(), 1, "exactly one entry");
    assert_eq!(liste[0].typ, ACCESS_ALLOWED_ACE_TYPE);
    assert_eq!(liste[0].sid.as_deref(), Some(eigen.as_slice()));
    assert_eq!(liste[0].maske, PIPE_MASKE);
    drop(griff);
    drop(lokal);
}

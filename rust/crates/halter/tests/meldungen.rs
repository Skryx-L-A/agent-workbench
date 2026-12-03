//! The message table of the event source `wb-halter` (Paket-Vertrag, OPEN 41; section 2.2a, "Ereignisprotokoll"), checked on
//! any system: the ids against `ereignis::ID` and `ereignis::ID_PANIK`, the bytes of the resource and of the object the build
//! script hands to the linker of `werkbank-halter.exe`. The writer is the one of `plattform`, tested there in full.

#[path = "../../plattform/meldungen/ressource.rs"]
mod ressource;
#[path = "../meldungen.rs"]
mod tabelle;

use halter::ereignis;

#[test]
fn die_ids_der_tabelle_sind_genau_die_des_halters() {
    assert_eq!(tabelle::IDS, [ereignis::ID, ereignis::ID_PANIK]);
    assert_eq!(
        tabelle::eintraege(),
        [(1, "%1".to_owned()), (2, "%1".to_owned())]
    );
}

#[test]
fn die_tabelle_von_wb_halter_hat_genau_diese_bytes() {
    let t = ressource::tabelle(&tabelle::eintraege()).expect("table");
    let mut soll: Vec<u8> = Vec::new();
    // one block, ids 1 to 2, entries at 16
    for w in [1u32, 1, 2, 16] {
        soll.extend_from_slice(&w.to_le_bytes());
    }
    // per id: length 12, flag MESSAGE_RESOURCE_UNICODE, "%1" in UTF-16LE, NUL, one NUL of padding
    for _ in 0..2 {
        soll.extend_from_slice(&[12, 0, 1, 0, b'%', 0, b'1', 0, 0, 0, 0, 0]);
    }
    assert_eq!(t, soll);
}

#[test]
fn das_objekt_von_wb_halter_traegt_die_tabelle() {
    let daten = ressource::tabelle(&tabelle::eintraege()).expect("table");
    let o = ressource::objekt(ressource::maschine("x86_64").expect("x64"), &daten);
    // 60 bytes of heads, 88 of directories and data entry, 40 of the table, 10 of the relocation, 36 of symbols, 4 of strings
    assert_eq!(o.len(), 60 + 88 + 40 + 10 + 36 + 4);
    assert_eq!(&o[0..2], &[0x64, 0x86]);
    assert_eq!(&o[20..28], b".rsrc\0\0\0");
    assert_eq!(&o[60 + 88..60 + 128], daten.as_slice());
}

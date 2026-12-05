//! The disk under Unix (`speicher::Unix`): one account holds the store, `werkbank-anmelden` writes the file itself, and a handing
//! over through the holder is refused (section 2.3, F7 b).
#![cfg(unix)]

use halter::ablage::Ablage;
use halter::speicher::{Abgelehnt, Speicher, Unix};

fn speicher() -> Unix {
    let uid = rustix::process::getuid().as_raw();
    let ordner = std::env::temp_dir().join(format!("halter-speicher-unix-{}", std::process::id()));
    Unix::neu(Ablage::neu(&ordner, uid), &ordner.join("kette"), uid)
}

/// The list lies per target only, the disk takes no handing over, and the call lays nothing down.
#[test]
fn unix_hat_keine_liste_je_konto_und_keine_uebergabe() {
    let s = speicher();
    assert!(!s.je_konto());
    assert!(!s.nimmt_uebergabe());
    assert_eq!(
        s.uebergeben("1000", "anmeldung.copilot", b"wert"),
        Err(Abgelehnt)
    );
}

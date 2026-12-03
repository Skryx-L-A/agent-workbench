//! Build script of `plattform`: for a Windows target the message table of the event source `wb-plattform` as a resource of the
//! program `wb-plattform.exe` (Paket-Vertrag, OPEN 41). It writes a COFF object with the section `.rsrc` into `OUT_DIR` and
//! hands it to the linker of the program only (`lld-link` for msvc, `ld` for gnu); no tool of the Windows SDK, no dependency.
//! For every other target it does nothing.

use std::io::Write as _;

#[path = "meldungen/ressource.rs"]
mod ressource;
#[path = "meldungen/tabelle.rs"]
mod tabelle;

fn melden(zeile: &str) {
    writeln!(std::io::stdout(), "{zeile}").expect("stdout of the build script");
}

fn main() {
    melden("cargo:rerun-if-changed=build.rs");
    melden("cargo:rerun-if-changed=meldungen/ressource.rs");
    melden("cargo:rerun-if-changed=meldungen/tabelle.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").expect("CARGO_CFG_TARGET_ARCH");
    let maschine = ressource::maschine(&arch).expect("a Windows architecture with a COFF machine");
    let daten =
        ressource::tabelle(&tabelle::eintraege()).expect("the message table of wb-plattform");
    let pfad = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"))
        .join("meldungen.obj");
    std::fs::write(&pfad, ressource::objekt(maschine, &daten))
        .expect("write the object of the message table");
    melden(&format!(
        "cargo:rustc-link-arg-bin=wb-plattform={}",
        pfad.display()
    ));
}

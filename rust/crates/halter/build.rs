//! Build script of `halter`: for a Windows target the message table of the event source `wb-halter` as a resource of the
//! program `werkbank-halter.exe` (Paket-Vertrag, OPEN 41). It writes a COFF object with the section `.rsrc` into `OUT_DIR` and
//! hands it to the linker of the program only (`lld-link` for msvc, `ld` for gnu); no tool of the Windows SDK, no dependency.
//! The writer of the resource is the one of the crate `plattform` (`../plattform/meldungen/ressource.rs`), so both sources
//! share one form. For every other target it does nothing.
//!
//! Under Windows the program also loads `secur32.dll` delayed, on its first call after `dllsuche::haerten`, the first step of
//! `main`: the functions it takes from `secur32.dll` (schannel below native-tls) are forwarders to `sspicli.dll`, which the
//! loader would otherwise take from the folder of the program before `main` (a dummy `sspicli.dll` in `lib\` stopped the start
//! with `0xC0000139`, 12.12.2026). Not in the list: `crypt32.dll` (no function the program takes from it is a forwarder) and
//! `vcruntime140.dll`, the C runtime, which runs before `main`. `tests/dll_suche_schutz.rs` and `tests/statische_importe.rs` of
//! `dllsuche` read this call.

use std::io::Write as _;

#[path = "../plattform/meldungen/ressource.rs"]
mod ressource;
#[path = "meldungen.rs"]
mod tabelle;

fn melden(zeile: &str) {
    writeln!(std::io::stdout(), "{zeile}").expect("stdout of the build script");
}

fn main() {
    melden("cargo:rerun-if-changed=build.rs");
    melden("cargo:rerun-if-changed=../plattform/meldungen/ressource.rs");
    melden("cargo:rerun-if-changed=meldungen.rs");
    dllsuche::bau::verzoegert("werkbank-halter", &["secur32.dll"]);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").expect("CARGO_CFG_TARGET_ARCH");
    let maschine = ressource::maschine(&arch).expect("a Windows architecture with a COFF machine");
    let daten = ressource::tabelle(&tabelle::eintraege()).expect("the message table of wb-halter");
    let pfad = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"))
        .join("meldungen.obj");
    std::fs::write(&pfad, ressource::objekt(maschine, &daten))
        .expect("write the object of the message table");
    melden(&format!(
        "cargo:rustc-link-arg-bin=werkbank-halter={}",
        pfad.display()
    ));
}

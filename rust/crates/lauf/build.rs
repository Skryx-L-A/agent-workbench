//! Build script of `lauf`: under Windows the program `werkbank-lauf` loads `secur32.dll` delayed, on its first call after
//! `dllsuche::haerten`, the first step of `main`. The functions the program takes from `secur32.dll` (schannel below
//! native-tls) are forwarders to `sspicli.dll`; the loader resolves a forwarder of a static import before `main` with the folder
//! of the program first, and `/DEPENDENTLOADFLAG:0x800` does not reach it (a dummy `sspicli.dll` in `bin\` stopped the start
//! with `0xC0000139`, 12.12.2026). Delayed, `secur32.dll` and `sspicli.dll` come from `System32` only. For `msvc` the delay holds
//! for `werkbank-lauf` only; for `gnu` the delayed import library counts for every program of the crate. For every other
//! target the script hands nothing to the linker.
//!
//! Not in the list: `crypt32.dll` and `authz.dll` (no function the program takes from them is a forwarder, and they name
//! `sspicli.dll` only among their delayed imports), `bcrypt.dll` and `userenv.dll` (the service programs import them too and
//! showed no library from their folder in the attrappe block), `vcruntime140.dll`, the C runtime, which runs before `main`, and
//! `bcryptprimitives.dll`, a `raw-dylib` import of `std` itself.
//!
//! `tests/dll_suche_schutz.rs` and `tests/statische_importe.rs` of `dllsuche` read this call: the program must start with
//! the first step, and in the build `secur32.dll` may not stand in the normal import table.

use std::io::Write as _;

fn main() {
    writeln!(std::io::stdout(), "cargo:rerun-if-changed=build.rs")
        .expect("stdout of the build script");
    dllsuche::bau::verzoegert("werkbank-lauf", &["secur32.dll"]);
}

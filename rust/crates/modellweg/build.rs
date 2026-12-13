//! Build script of `modellweg`: under Windows the program loads `secur32.dll` delayed, on its first call after
//! `dllsuche::haerten`, the first step of `main`. The functions the program takes from `secur32.dll` (schannel below
//! native-tls) are forwarders to `sspicli.dll`; the loader resolves a forwarder of a static import before `main` with the folder
//! of the program first, and `/DEPENDENTLOADFLAG:0x800` does not reach it (a dummy `sspicli.dll` in `bin\` stopped the start
//! with `0xC0000139`, 12.12.2026). Delayed, `secur32.dll` and `sspicli.dll` come from `System32` only. The delivery builds
//! `x86_64-pc-windows-gnu`, where `dllsuche::bau` builds the delayed import library with `dlltool`. For every other target the
//! script hands nothing to the linker.
//!
//! Not in the list: `crypt32.dll` and `bcryptprimitives.dll`. No function the program takes from `crypt32.dll` is a forwarder,
//! and `crypt32.dll` names `sspicli.dll` only among its delayed imports. `bcryptprimitives.dll` is a `raw-dylib` import of
//! `std` itself.
//!
//! `tests/dll_suche_schutz.rs` and `tests/statische_importe.rs` of `dllsuche` read this call: the program must start with
//! the first step, and in the build `secur32.dll` may not stand in the normal import table.

use std::io::Write as _;

fn main() {
    writeln!(std::io::stdout(), "cargo:rerun-if-changed=build.rs")
        .expect("stdout of the build script");
    dllsuche::bau::verzoegert("modellweg", &["secur32.dll"]);
}

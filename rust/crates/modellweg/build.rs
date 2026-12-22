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
//!
//! For `x86_64-pc-windows-gnu` the script also hands `-Wl,--undefined=_load_config_used` to the linker, for every program of the
//! crate (the program and its tests). Without it, `--gc-sections` of GNU ld dropped the section of the load configuration of
//! `winsys` in a debug build while ld still wrote entry 10 (RVA `0xC0000000`, size 0), and Windows refused the program with error
//! 193 (measured 11 of 22 test programs, GNU ld 2.47, 18.12.2026; with the argument 0 of 22). A program of the crate that does not
//! link `winsys` then takes the load configuration of the mingw runtime (size `0x138`); `modellweg.exe` carries the one of `winsys`
//! (`0x140`), as the gate crt asks (contract `modellweg`, "Ladekonfiguration unter gnu").

use std::io::Write as _;

fn main() {
    writeln!(std::io::stdout(), "cargo:rerun-if-changed=build.rs")
        .expect("stdout of the build script");
    dllsuche::bau::verzoegert("modellweg", &["secur32.dll"]);
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let gnu = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "gnu");
    if windows && gnu {
        writeln!(
            std::io::stdout(),
            "cargo:rustc-link-arg=-Wl,--undefined=_load_config_used"
        )
        .expect("stdout of the build script");
    }
}

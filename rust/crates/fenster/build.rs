//! Build script of `fenster`: under Windows (`msvc`) the window loads the libraries below delayed, on their first call after
//! `dllsuche::haerten`, the first step of `main`. The flag `/DEPENDENTLOADFLAG:0x800` covers only the import table of the
//! window itself; the imports of an imported library would come from the program folder first (`opengl32.dll` loaded a dummy
//! `glu32.dll` from `bin\` and the start ended with `0xC0000139`). Delayed, each library and its own imports come from
//! `System32` only. For every other target the script hands nothing to the linker (`gnu` with a warning).
//!
//! The list is every direct import of the window that is neither a `KnownDLL` nor an API set and can be delayed:
//! - `opengl32.dll` (glutin, the OpenGL of eframe): it imports `glu32.dll` and others that are no `KnownDLLs`.
//! - `dwmapi.dll` (winit, the frame of the window): not a `KnownDLL`.
//! - `uxtheme.dll` (winit, the theme of the window): not a `KnownDLL`.
//! - `uiautomationcore.dll` (accesskit, the tree for screen readers): not a `KnownDLL`.
//!
//! Not in the list: the `KnownDLLs` (`kernel32`, `user32`, `gdi32`, `imm32`, `ole32`, `oleaut32`, `shell32`, `advapi32`,
//! `combase`), which the system takes from its own section; `vcruntime140.dll`, the C runtime, which runs before `main`;
//! `bcryptprimitives.dll`, a `raw-dylib` import of `std` itself, which this list does not touch.
//!
//! `tests/dll_suche_schutz.rs` and `tests/statische_importe.rs` of `dllsuche` read this call: the program must start with
//! the first step, and in the build no library of the list may stand in the normal import table.

use std::io::Write as _;

fn main() {
    writeln!(std::io::stdout(), "cargo:rerun-if-changed=build.rs")
        .expect("stdout of the build script");
    dllsuche::bau::verzoegert(
        "werkbank-fenster",
        &[
            "opengl32.dll",
            "dwmapi.dll",
            "uxtheme.dll",
            "uiautomationcore.dll",
        ],
    );
}

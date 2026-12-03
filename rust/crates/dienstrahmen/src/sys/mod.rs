//! The system part of the frame. Windows: the submodule `windows`, the only place of the crate with `unsafe`; it declares the few
//! Win32 calls itself (`advapi32`, `kernel32`), so the crate needs no package. Other systems have no service of the frame: the
//! module is empty there, and a service ends on them before it reaches the frame (for `wb-plattform` with exit code 69).

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[cfg(windows)]
pub use windows::{
    Dienst, FreierDienst, Halt, Lauf, Server, Stop, WinVerbindung, eigene_sid, protokoll_ereignis,
    protokoll_ereignis_von, rechte_setzen, sid_text, starten, starten_frei, stop_ereignis,
    token_nutzer, wiederanlauf_lesen, wiederanlauf_setzen,
};

//! The system part of the frame. Windows: the submodule `windows`, the only place of the crate with `unsafe`; it declares the few
//! Win32 calls itself (`advapi32`, `kernel32`), so the crate needs no package. Other systems have no service of the frame: the
//! module holds only `dienst_lesen` there, which fails (fail closed), and a service ends on them before it reaches the frame (for
//! `wb-plattform` with exit code 69).

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

#[cfg(windows)]
pub use windows::{
    Dienst, FreierDienst, Halt, Lauf, Server, Stop, WinVerbindung, dienst_lesen, eigene_sid,
    protokoll_ereignis, protokoll_ereignis_von, rechte_setzen, sid_text, starten, starten_frei,
    stop_ereignis, token_nutzer, wiederanlauf_lesen, wiederanlauf_setzen,
};

/// Outside Windows there is no service control manager: the read of a service is not possible (fail closed, never "missing").
///
/// # Errors
/// Always [`std::io::ErrorKind::Unsupported`].
#[cfg(not(windows))]
pub fn dienst_lesen(_name: &str) -> std::io::Result<Option<crate::dienstlage::DienstLage>> {
    Err(std::io::ErrorKind::Unsupported.into())
}

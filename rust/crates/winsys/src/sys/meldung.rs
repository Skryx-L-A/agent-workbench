//! Windows: the console of the own process and a message window, for a program that ends before its window stands (the window
//! of the pilot without OpenGL 2.0, exit code 69). Two calls, each the one `unsafe` of its function: `GetConsoleProcessList` of
//! `kernel32` and `MessageBoxW` of `user32`.

use windows_sys::Win32::System::Console::GetConsoleProcessList;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

use crate::Fehler;

/// The number of processes attached to the console of this process (`GetConsoleProcessList`), read into a list of two entries:
/// 1 is this process alone, 2 or more is a console shared with others (the call returns the full number when the list is too
/// short), 0 is no console or a failed call.
pub(crate) fn konsole_prozesse() -> u32 {
    let mut liste = [0_u32; 2];
    // SAFETY: `liste` is a writable array of two u32 that lives for the call, and its length 2 is passed; the call writes at
    // most that many entries.
    unsafe { GetConsoleProcessList(liste.as_mut_ptr(), 2) }
}

/// Shows the message window with the title `titel`, the text `text`, the icon of an error and one button, and waits for the
/// click. The caller has checked that neither string holds NUL.
pub(crate) fn meldungsfenster(titel: &str, text: &str) -> Result<(), Fehler> {
    let titel: Vec<u16> = titel.encode_utf16().chain(std::iter::once(0)).collect();
    let text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: both buffers end with NUL and live for the call; no owner window (null), flags MB_OK | MB_ICONERROR.
    let antwort = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            titel.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
    if antwort != 0 {
        return Ok(());
    }
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    Err(Fehler::aus_win32(code.cast_unsigned()))
}

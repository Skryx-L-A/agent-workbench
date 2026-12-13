//! Unix: stdout reaches no reader when it is the null device. The report channel is a Unix stream socket.

use std::fs::{self, File, Metadata};
use std::io::{self, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

/// True when stdout is the null device, or closed. The standard library opens `/dev/null` for a closed stdout before
/// `main`, so a closed stdout arrives here as the null device; a line written there reaches no one, and the write succeeds.
/// A stdout that cannot even be duplicated counts as closed. When `/dev/null` is no character device, nothing can be told
/// and the answer is false.
pub(crate) fn stdout_ohne_leser() -> bool {
    let Ok(eigen) = io::stdout().as_fd().try_clone_to_owned() else {
        return true;
    };
    let Some(null) = fs::metadata("/dev/null").ok().and_then(|m| geraet(&m)) else {
        return false;
    };
    File::from(eigen).metadata().ok().and_then(|m| geraet(&m)) == Some(null)
}

/// Connects to the Unix stream socket `ort`, writes `zeile` in one call and closes (section 15.3, point 4). Every failure is
/// dropped: no second try, no answer read, no line about it.
pub(crate) fn melden(ort: &str, zeile: &[u8]) {
    if let Ok(mut kanal) = UnixStream::connect(ort) {
        let _ = kanal.write_all(zeile);
    }
}

/// The device number of a character device, otherwise `None`.
fn geraet(m: &Metadata) -> Option<u64> {
    m.file_type().is_char_device().then(|| m.rdev())
}

/// The place of the gate that a shell at `<ordner>/wb-gate.js` starts (contract, section 7a): two parts above the folder of
/// the shell, `werkbank-gate`; purely lexical, like `join` of the shell. `None` when the folder has no two parts above it.
pub(crate) fn gate_der_huelle(ordner: &Path) -> Option<PathBuf> {
    Some(ordner.parent()?.parent()?.join("werkbank-gate"))
}

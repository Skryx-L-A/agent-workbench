//! Unix: stdout reaches no reader when it is the null device.

use std::fs::{self, File, Metadata};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};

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

/// The device number of a character device, otherwise `None`.
fn geraet(m: &Metadata) -> Option<u64> {
    m.file_type().is_char_device().then(|| m.rdev())
}

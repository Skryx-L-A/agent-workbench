//! The base folder of the test folders of the shell.
//!
//! Every write of the store and of the chain ends with `fsync`. On a busy btrfs disk one such call took seconds, and the tests
//! with files ran past the time limit of cargo-mutants although their mutant had already failed other tests. Under Linux the
//! tests therefore take `/tmp` when it is a writable tmpfs that is closed for others (as inside the enclosure of the gate);
//! everywhere else the temp folder as before. The checks under test look at the folder itself, at `.git` above it and, for the
//! default of the admins, at the folders above, which must not be open for others: a `/tmp` closed for others keeps every one
//! of these cases reachable, and an open `/tmp` is never taken in place of another temp folder.

use std::path::PathBuf;

/// `/tmp` under Linux when it is a writable tmpfs closed for others, else [`std::env::temp_dir`].
pub(crate) fn basis() -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        // `f_type` is signed or unsigned and of either width by the system; `i128` holds every one of them
        const TMPFS_MAGIC: i128 = 0x0102_1994;
        let tmpfs = rustix::fs::statfs("/tmp").is_ok_and(|s| i128::from(s.f_type) == TMPFS_MAGIC);
        let geschlossen = rustix::fs::stat("/tmp").is_ok_and(|s| s.st_mode & 0o022 == 0);
        if tmpfs && geschlossen && rustix::fs::access("/tmp", rustix::fs::Access::WRITE_OK).is_ok()
        {
            return PathBuf::from("/tmp");
        }
    }
    std::env::temp_dir()
}

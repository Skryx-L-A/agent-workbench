//! Windows: stdout reaches no reader when the process has no stdout handle.

use std::io;
use std::os::windows::io::AsRawHandle;

/// True when the process has no stdout handle. The standard library then gives a null handle and lets every write succeed
/// without writing anything (derived from its documentation; measured only in the cross build). The device `NUL` is not
/// recognised here.
pub(crate) fn stdout_ohne_leser() -> bool {
    io::stdout().as_raw_handle().is_null()
}

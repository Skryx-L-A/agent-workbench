//! Windows: stdout reaches no reader when the process has no stdout handle. The report channel is not built under Windows.

use std::io;
use std::os::windows::io::AsRawHandle;

/// True when the process has no stdout handle. The standard library then gives a null handle and lets every write succeed
/// without writing anything (derived from its documentation; measured only in the cross build). The device `NUL` is not
/// recognised here.
pub(crate) fn stdout_ohne_leser() -> bool {
    io::stdout().as_raw_handle().is_null()
}

/// The report channel under Windows: the option is taken and nothing is sent until the channel is built there (section 15.3,
/// point 3; contract `dienst`, section 22, point 12).
pub(crate) fn melden(_ort: &str, _zeile: &[u8]) {}

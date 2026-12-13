//! Overwriting a secret with zeros so that the compiler keeps the writes: one volatile write per byte, then a compiler fence, so
//! the writes are neither removed as dead stores before the buffer is freed nor moved after that. Built on every system.

use std::sync::atomic::{Ordering, compiler_fence};

/// Overwrites every byte of `puffer` with 0.
pub(crate) fn nullen(puffer: &mut [u8]) {
    for byte in puffer.iter_mut() {
        // SAFETY: `byte` is a unique reference to one initialized, aligned `u8` inside `puffer`; the write covers exactly that
        // one byte, so all writes together stay within the `puffer.len()` bytes of the buffer. `write_volatile` has no return
        // value to check.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

// unsafe_code positive: an `unsafe impl` is a Warning. It is outside any function,
// so it belongs to the file unit.
// Expected: Warning on line 7, unit unsafe_code_unsafe_impl.
pub struct Handle(*mut u8);

// SAFETY: the pointer is never shared between threads.
unsafe impl Send for Handle {}

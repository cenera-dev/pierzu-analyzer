// unsafe_code positive: an `unsafe fn` whose doc has a `# Safety` heading (not in a code block or a list item) is Info.
// Without it the fn stays a Warning. The heading does not explain an `unsafe` block or `unsafe impl`.
// Expected: Info on lines 10, 17, 24 and 32; Warning on lines 11, 18, 25, 33, 37, 38, 42, 43, 49, 55, 60, 61, 65 and 66.
pub struct Handle(*mut u8);

/// Reads the byte at `p`.
///
/// # Safety
/// `p` must point to a byte that is valid to read.
pub unsafe fn read(p: *const u8) -> u8 {
    unsafe { *p }
}

/// # Safety
/// The caller passes a valid pointer.
#[inline]
pub unsafe extern "C" fn write(p: *mut u8) {
    unsafe { *p = 0 };
}

#[doc = "Clears the byte at `p`."]
#[doc = "# Safety"]
#[doc = "`p` must be valid to write."]
pub unsafe fn clear(p: *mut u8) {
    unsafe { *p = 0 };
}

/** Sets the byte at `p`.
 *
 * ## Safety
 * `p` must be valid to write. */
pub unsafe fn set(p: *mut u8) {
    unsafe { *p = 2 };
}

/// Reads the byte at `p` without a safety section.
pub unsafe fn peek(p: *const u8) -> u8 {
    unsafe { *p }
}

/// Safety: a word, not a heading.
pub unsafe fn poke(p: *mut u8) {
    unsafe { *p = 1 };
}

pub fn first(data: &[u8]) -> u8 {
    /// # Safety
    /// A doc comment above a block is not about the block.
    let byte = unsafe { *data.as_ptr() };
    byte
}

/// # Safety
/// The pointer is never shared.
unsafe impl Send for Handle {}

/// ```
/// # Safety
/// ```
pub unsafe fn fenced(p: *mut u8) {
    unsafe { *p = 3 };
}

/// * # Safety
pub unsafe fn listed(p: *mut u8) {
    unsafe { *p = 4 };
}

// unsafe_code positive: unsafe code with a `// SAFETY:` comment directly above it (only attributes or other comments
// between), or as the first line inside an `unsafe` block, is Info. Without one it stays a Warning.
// Expected: Info on lines 9, 15, 20, 29, 31 and 36; Warning on lines 40, 41, 47, 51, 56, 61, 66 and 67.
pub struct Handle(*mut u8);

// SAFETY: the pointer is never shared between threads.
// It is only read by its owner.
#[allow(dead_code)]
unsafe impl Send for Handle {}

pub fn first(data: &[u8]) -> u8 {
    // SAFETY: the caller passes a slice that is not empty.
    // The length is checked by `checked_first`.
    #[allow(unused_unsafe)]
    let byte = unsafe { *data.as_ptr() };
    byte
}

pub fn second(data: &[u8]) -> u8 {
    unsafe {
        // SAFETY: the caller passes a slice of two bytes or more.
        *data.as_ptr().add(1)
    }
}

/// Reads the byte at `p`.
// SAFETY: the caller must pass a valid pointer.
#[inline]
pub unsafe fn read(p: *const u8) -> u8 {
    /* SAFETY: the function's own contract. */
    unsafe { *p }
}

pub fn third(data: &[u8]) -> u8 {
    /* SAFETY: the caller passes three bytes or more. */
    unsafe { *data.as_ptr().add(2) }
}

/// SAFETY: a doc comment is not the comment.
pub unsafe fn write(p: *mut u8) {
    unsafe { *p = 0 };
}

pub fn fourth(data: &[u8]) -> u8 {
    // SAFETY: a statement between the comment and the block.
    let index = 3;
    unsafe { *data.as_ptr().add(index) }
}

pub fn fifth(data: &[u8]) -> u8 {
    unsafe { *data.as_ptr().add(4) } // SAFETY: after the code, not above it.
}

pub fn sixth(data: &[u8]) -> u8 {
    let index = 5; // SAFETY: a comment after the code of the line above.
    unsafe { *data.as_ptr().add(index) }
}

// SAFETY: a blank line stands between this comment and the code.

unsafe impl Sync for Handle {}

pub fn seventh(data: &[u8], first: bool) -> u8 {
    // SAFETY: one comment above a statement does not explain every block inside it.
    let byte = match first {
        true => unsafe { *data.as_ptr() },
        false => unsafe { *data.as_ptr().add(1) },
    };
    byte
}
